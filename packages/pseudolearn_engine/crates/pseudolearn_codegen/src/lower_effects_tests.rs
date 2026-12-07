use crate::{TargetConfig, compile_module_to_object};
use object::{Object, ObjectSymbol};
use pseudolearn_ir::parse_module;

const PURE_ONLY_MODULE: &str = "module P es\nclass \"$effect:JsonValue\" {}\nfunc @main() -> unit {\nb0() mass 0:\n  %0 = value.undefined obj<\"$effect:JsonValue\">\n  %1 = cell.local obj<\"$effect:JsonValue\"> @1:1-1:2\n  %2 = effect_call %0, json_object, obj<\"$effect:JsonValue\">, n1, %1 @1:1-1:2\n  return\n}\n";

const CLOCK_MODULE: &str = "module P es\nclass \"$effect:Clock\" {}\nfunc @main() -> unit {\nb0() mass 0:\n  %0 = value.undefined obj<\"$effect:Clock\">\n  %1 = cell.local i64 @1:1-1:2\n  %2 = cell.local i64 @1:1-1:2\n  %3 = cell.local str @1:1-1:2\n  %4 = effect_call %0, clock_now, i64, n1, %1, %2, %3 @1:1-1:2\n  return\n}\n";

fn undefined_symbols(source: &str) -> Result<Vec<String>, String> {
    let module = parse_module(source).map_err(|error| error.to_string())?;
    let target = TargetConfig::host();
    let compiled = compile_module_to_object(&module, &target).map_err(|error| error.to_string())?;
    let parsed =
        object::File::parse(compiled.bytes.as_slice()).map_err(|error| error.to_string())?;
    Ok(parsed
        .symbols()
        .filter(|symbol| symbol.is_undefined())
        .filter_map(|symbol| symbol.name().ok().map(str::to_owned))
        .collect())
}

#[test]
fn pure_only_module_imports_library_call_and_not_effect_call() -> Result<(), String> {
    let symbols = undefined_symbols(PURE_ONLY_MODULE)?;
    assert!(
        symbols
            .iter()
            .any(|symbol| symbol.ends_with("rt_aot_library_call"))
    );
    assert!(
        !symbols
            .iter()
            .any(|symbol| symbol.ends_with("rt_aot_effect_call"))
    );
    Ok(())
}

#[test]
fn host_effect_module_imports_effect_call() -> Result<(), String> {
    let symbols = undefined_symbols(CLOCK_MODULE)?;
    assert!(
        symbols
            .iter()
            .any(|symbol| symbol.ends_with("rt_aot_effect_call"))
    );
    Ok(())
}
