use super::super::{Fuel, RunExit, RunOptions, create_owned_machine, load, run_with_options};
use pseudolearn_bytecode::compile_text;
use pseudolearn_runtime::{CollectionPolicy, MemoryOptions};

fn recursive_concat_program() -> Result<crate::LoadedProgram, String> {
    let source = "\
module P es
func @build(%0: i64, %1: str) -> str {
b0() mass 0:
  %2 = const.i64 0
  %3 = int.cmp le, %0, %2
  branch %3, b2(), b1()
b1() mass 0:
  %4 = const.i64 1
  %5 = int.sub %0, %4 @1:1-1:8
  %6 = const.str \"x\"
  %7 = text.concat %1, %6 @1:1-1:8
  %8 = call @build(%5, %7) @1:1-1:8
  return %8
b2() mass 0:
  return %1
}
func @main() -> unit {
b0() mass 0:
  %0 = const.i64 1000
  %1 = const.str \"\"
  %2 = call @build(%0, %1) @2:1-2:8
  %3 = text.length %2 @3:1-3:8
  out.write %3, newline @4:1-4:8
  return
}
";
    let bytecode = compile_text(source).map_err(|error| format!("{error:?}"))?;
    load(&bytecode).map_err(|error| format!("{error:?}"))
}

#[test]
fn recursive_concat_without_gc_builds_zero_roots() -> Result<(), String> {
    let program = recursive_concat_program()?;
    let options = RunOptions {
        depth: 2000,
        memory: MemoryOptions {
            cells: 1 << 22,
            collection_minimum: 1 << 20,
            ..MemoryOptions::default()
        },
        ..RunOptions::default()
    };
    let mut machine = create_owned_machine(program, Fuel::unlimited(), options)
        .map_err(|error| format!("{error:?}"))?;
    let mut exit = None;
    while exit.is_none() {
        exit = machine.run_to_boundary(usize::MAX);
    }
    assert!(matches!(exit, Some(RunExit::Completed(_))));
    assert_eq!(machine.output, "1000\n");
    assert_eq!(machine.root_collections.get(), 0);
    Ok(())
}

#[test]
fn forced_gc_and_inspect_memory_preserve_semantics_and_counts() -> Result<(), String> {
    let program = recursive_concat_program()?;
    let forced = RunOptions {
        depth: 2000,
        memory: MemoryOptions {
            cells: 1_000_000,
            collection: CollectionPolicy::Forced,
            ..MemoryOptions::default()
        },
        ..RunOptions::default()
    };
    let forced_result = run_with_options(&program, Fuel::unlimited(), forced);
    assert!(matches!(forced_result.exit, RunExit::Completed(_)));
    assert_eq!(forced_result.output, "1000\n");

    let inspected = RunOptions {
        depth: 2000,
        inspect_memory: true,
        memory: MemoryOptions {
            cells: 1 << 22,
            collection_minimum: 1 << 20,
            ..MemoryOptions::default()
        },
        ..RunOptions::default()
    };
    let inspected_result = run_with_options(&program, Fuel::unlimited(), inspected);
    assert_eq!(inspected_result.output, "1000\n");
    assert!(!inspected_result.memory_counts.is_empty());
    Ok(())
}
