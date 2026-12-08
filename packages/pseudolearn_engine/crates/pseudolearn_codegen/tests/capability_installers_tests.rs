#![forbid(unsafe_code)]

use object::{Object, ObjectSymbol};
use pseudolearn_aot_rt::{AotLimits, BooleanWords, ExecutableSettings};
use pseudolearn_codegen::{
    ENABLE_LOCAL_ZONE_SYMBOL, ENABLE_NETWORK_SYMBOL, TargetConfig,
    compile_module_to_executable_object,
};
use pseudolearn_ir::parse_module;

fn settings() -> ExecutableSettings {
    ExecutableSettings {
        source_name: "p.pseudo".to_owned(),
        locale: "en".to_owned(),
        forced_collection: false,
        limits: AotLimits::default(),
        boolean_words: BooleanWords {
            truth: "true".to_owned(),
            falsity: "false".to_owned(),
        },
        site_boolean_words: Vec::new(),
        error_template: "{path}\n".to_owned(),
        warning_template: "{path}\n".to_owned(),
        information_template: "{path}\n".to_owned(),
        exhausted_template: "{path}\n".to_owned(),
        source_names: Vec::new(),
    }
}

fn undefined_symbols(source: &str) -> Result<Vec<String>, String> {
    let module = parse_module(source)?;
    let compiled = compile_module_to_executable_object(
        &module,
        &TargetConfig::host().with_verification(),
        &settings(),
    )
    .map_err(|error| error.to_string())?;
    let file = object::File::parse(compiled.bytes.as_slice()).map_err(|error| error.to_string())?;
    let mut names = Vec::new();
    for symbol in file.symbols() {
        if symbol.is_undefined()
            && let Ok(name) = symbol.name()
        {
            names.push(name.strip_prefix('_').unwrap_or(name).to_owned());
        }
    }
    Ok(names)
}

#[test]
fn executable_without_effects_omits_capability_installers() -> Result<(), String> {
    let symbols =
        undefined_symbols("module P es\nfunc @main() -> unit {\nb0() mass 0:\n  return\n}\n")?;
    assert!(!symbols.iter().any(|name| name == ENABLE_NETWORK_SYMBOL));
    assert!(!symbols.iter().any(|name| name == ENABLE_LOCAL_ZONE_SYMBOL));
    Ok(())
}

#[test]
fn executable_with_clock_local_now_imports_local_zone_installer() -> Result<(), String> {
    let source = "module P es
class \"$effect:Clock\" {}
class \"$effect:DateTime\" {}
func @main() -> unit {
b0() mass 0:
  %0 = value.undefined obj<\"$effect:Clock\">
  %1 = cell.local i64 @1:1-1:2
  %2 = cell.local i64 @1:1-1:2
  %3 = cell.local str @1:1-1:2
  %4 = effect_call %0, clock_local_now, obj<\"$effect:DateTime\">, n1, %1, %2, %3 @1:1-1:2
  return
}
";
    let symbols = undefined_symbols(source)?;
    assert!(!symbols.iter().any(|name| name == ENABLE_NETWORK_SYMBOL));
    assert!(symbols.iter().any(|name| name == ENABLE_LOCAL_ZONE_SYMBOL));
    Ok(())
}

#[test]
fn executable_with_network_send_in_await_imports_network_installer() -> Result<(), String> {
    let source = "module P es
class \"$effect:Network\" {}
class \"$effect:HttpRequest\" {}
class \"$effect:HttpResponse\" {}
func @main() -> unit {
b0() mass 0:
  %0 = value.undefined obj<\"$effect:Network\">
  %1 = value.undefined obj<\"$effect:HttpRequest\">
  %2 = cell.local i64 @1:1-1:2
  %3 = cell.local i64 @1:1-1:2
  %4 = cell.local str @1:1-1:2
  %5 = effect.await %0, network_send, obj<\"$effect:HttpResponse\">, n1, %1, %2, %3, %4 @1:1-1:2
  return
}
";
    let symbols = undefined_symbols(source)?;
    assert!(symbols.iter().any(|name| name == ENABLE_NETWORK_SYMBOL));
    assert!(!symbols.iter().any(|name| name == ENABLE_LOCAL_ZONE_SYMBOL));
    Ok(())
}
