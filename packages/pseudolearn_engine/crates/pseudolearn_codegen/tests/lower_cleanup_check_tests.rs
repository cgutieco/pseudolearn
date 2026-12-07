#![forbid(unsafe_code)]

use object::{Object, ObjectSection, ObjectSymbol, RelocationTarget};
use pseudolearn_codegen::{
    CompiledObject, TargetConfig, compile_module_to_object, function_symbol,
};
use pseudolearn_ir::parse_module;
use std::collections::BTreeSet;
use std::str::FromStr;

const CHECKED: &str = "module P es
func suspendible @Spin() -> unit {
b0() mass 0:
  task.cancel_point b2()
  task.cleanup_check b2()
  jump b1()
b1() mass 0:
  return @3:1-3:2
b2() mass 0:
  return @4:1-4:2
}
func suspendible @main() -> unit {
b0() mass 0:
  return @5:1-5:2
}
";

const CHECK_ENTRY: &str = "rt_aot_task_cleanup_check";

fn compiled(source: &str) -> Result<CompiledObject, String> {
    let module = parse_module(source).map_err(|error| format!("{error:?}"))?;
    let triple = target_lexicon::Triple::from_str("x86_64-unknown-linux-musl")
        .map_err(|error| error.to_string())?;
    compile_module_to_object(&module, &TargetConfig::for_triple(triple).with_inspection())
        .map_err(|error| error.to_string())
}

fn called_entries(bytes: &[u8], function: usize) -> Result<BTreeSet<String>, String> {
    let file = object::File::parse(bytes).map_err(|error| error.to_string())?;
    let symbol = file
        .symbols()
        .find(|symbol| symbol.name() == Ok(function_symbol(function).as_str()))
        .ok_or("missing function symbol")?;
    let range = symbol.address()..symbol.address().saturating_add(symbol.size());
    let mut called = BTreeSet::new();
    for section in file.sections() {
        for (offset, relocation) in section.relocations() {
            let RelocationTarget::Symbol(index) = relocation.target() else {
                continue;
            };
            let target = file
                .symbol_by_index(index)
                .map_err(|error| error.to_string())?;
            if range.contains(&offset)
                && let Ok(name) = target.name()
            {
                called.insert(name.to_owned());
            }
        }
    }
    Ok(called)
}

#[test]
fn a_cleanup_check_calls_the_runtime_and_branches_on_its_answer() -> Result<(), String> {
    let object = compiled(CHECKED)?;
    let called = called_entries(&object.bytes, 0)?;
    assert!(called.contains(CHECK_ENTRY), "{called:?}");
    let clif = object.inspection.first().ok_or("missing inspection")?;
    let call = clif.find("= call ").ok_or("missing call")?;
    let after_call = clif.get(call..).unwrap_or_default();
    assert!(after_call.contains("brif"), "{clif}");
    Ok(())
}

#[test]
fn functions_without_cleanup_checks_never_call_the_check_entry() -> Result<(), String> {
    let object = compiled(CHECKED)?;
    assert!(!called_entries(&object.bytes, 1)?.contains(CHECK_ENTRY));
    Ok(())
}

#[test]
fn a_cleanup_check_to_an_unknown_block_is_rejected() {
    let broken = CHECKED.replace("task.cleanup_check b2()", "task.cleanup_check b9()");
    assert!(compiled(&broken).is_err());
}
