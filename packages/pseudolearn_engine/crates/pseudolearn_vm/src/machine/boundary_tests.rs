use super::super::{
    Fuel, RunExit, RunOptions, create_owned_machine, load, machine_event_count, machine_output,
};
use crate::TwinMode;
use pseudolearn_bytecode::compile_text;

#[test]
fn run_to_boundary_stops_on_output_input_event_target_and_exit() -> Result<(), String> {
    let source = "module P es\nfunc @main() -> unit {\nb0() mass 2:\n  stmt.enter @1:1-1:10\n  %0 = const.i64 1\n  out.write %0, newline @1:1-1:10\n  stmt.exit @1:1-1:10\n  stmt.enter @2:1-2:10\n  %1 = in.read str @2:1-2:10\n  out.write %1, newline @2:1-2:10\n  stmt.exit @2:1-2:10\n  return\n}\n";
    let bytecode = compile_text(source).map_err(|error| format!("{error:?}"))?;
    let loaded = load(&bytecode).map_err(|error| format!("{error:?}"))?;
    let options = RunOptions {
        twin_mode: TwinMode::Probed,
        inputs: vec!["hola".to_owned()],
        ..RunOptions::default()
    };
    let mut machine = create_owned_machine(loaded, Fuel::unlimited(), options)
        .map_err(|error| format!("{error:?}"))?;

    assert!(machine.run_to_boundary(1).is_none());
    assert_eq!(machine_event_count(&machine), 1);

    assert!(machine.run_to_boundary(usize::MAX).is_none());
    assert_eq!(machine_output(&machine), "1\n");

    assert!(machine.run_to_boundary(usize::MAX).is_none());
    assert_eq!(machine.input_consumed_count(), 1);

    assert!(machine.run_to_boundary(usize::MAX).is_none());
    assert_eq!(machine_output(&machine), "1\nhola\n");

    let exit = machine.run_to_boundary(usize::MAX);
    assert!(matches!(exit, Some(RunExit::Completed(_))));
    Ok(())
}

#[test]
fn run_to_boundary_handles_empty_program_and_multi_event_overshoot() -> Result<(), String> {
    let empty_source = "module P es\nfunc @main() -> unit {\nb0() mass 0:\n  return\n}\n";
    let bytecode = compile_text(empty_source).map_err(|error| format!("{error:?}"))?;
    let loaded = load(&bytecode).map_err(|error| format!("{error:?}"))?;
    let mut machine = create_owned_machine(loaded, Fuel::unlimited(), RunOptions::default())
        .map_err(|error| format!("{error:?}"))?;
    assert!(matches!(
        machine.run_to_boundary(100),
        Some(RunExit::Completed(_))
    ));

    let call_source = "module P es\nfunc @helper() -> i64 {\nb0() mass 0:\n  %0 = const.i64 5\n  return %0\n}\nfunc @main() -> unit {\nb0() mass 0:\n  %0 = call @helper() @1:1-1:8\n  out.write %0, newline @1:1-1:8\n  return\n}\n";
    let call_bytecode = compile_text(call_source).map_err(|error| format!("{error:?}"))?;
    let call_loaded = load(&call_bytecode).map_err(|error| format!("{error:?}"))?;
    let probed = RunOptions {
        twin_mode: TwinMode::Probed,
        ..RunOptions::default()
    };
    let mut probed_machine = create_owned_machine(call_loaded, Fuel::unlimited(), probed)
        .map_err(|error| format!("{error:?}"))?;
    assert!(probed_machine.run_to_boundary(1).is_none());
    assert!(machine_event_count(&probed_machine) >= 1);
    Ok(())
}
