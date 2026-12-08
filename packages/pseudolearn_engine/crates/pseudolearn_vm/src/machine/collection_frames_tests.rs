use super::super::{
    Fuel, RunExit, RunOptions, TwinMode, create_owned_machine, load, resume_machine,
    snapshot_machine,
};
use pseudolearn_bytecode::compile_text;

fn reference_visible_depth(machine: &super::Machine<'_>) -> u32 {
    u32::try_from(
        machine
            .frames
            .iter()
            .filter(|frame| !frame.function.name.starts_with("@__collection."))
            .count()
            .saturating_add(usize::from(
                !machine.current.name.starts_with("@__collection."),
            )),
    )
    .unwrap_or(1)
}

#[test]
fn visible_depth_matches_frame_traversal_across_calls_helpers_and_restore() -> Result<(), String> {
    let source = "\
module P es
func @leaf(%0: i64) -> i64 {
b0() mass 0:
  %1 = const.i64 1
  %2 = int.add %0, %1 @1:1-1:8
  return %2
}
func @__collection.helper(%0: i64) -> i64 {
b0() mass 0:
  %1 = call @leaf(%0) @2:1-2:8
  return %1
}
func @recurse(%0: i64) -> i64 {
b0() mass 0:
  %1 = const.i64 0
  %2 = int.cmp le, %0, %1
  branch %2, b1(), b2()
b1() mass 0:
  %3 = call @__collection.helper(%0) @3:1-3:8
  return %3
b2() mass 0:
  %4 = const.i64 1
  %5 = int.sub %0, %4 @4:1-4:8
  %6 = call @recurse(%5) @5:1-5:8
  return %6
}
func @main() -> i64 {
b0() mass 0:
  %0 = const.i64 3
  %1 = call @recurse(%0) @6:1-6:8
  return %1
}
";
    let bytecode = compile_text(source).map_err(|error| format!("{error:?}"))?;
    let program = load(&bytecode).map_err(|error| format!("{error:?}"))?;
    let options = RunOptions {
        twin_mode: TwinMode::Probed,
        ..RunOptions::default()
    };
    let mut machine = create_owned_machine(program.clone(), Fuel::unlimited(), options.clone())
        .map_err(|error| format!("{error:?}"))?;

    let mut observed_helper = false;
    loop {
        assert_eq!(machine.current_depth(), reference_visible_depth(&machine));
        if machine.current.name.starts_with("@__collection.") {
            observed_helper = true;
        }
        let image = snapshot_machine(&machine);
        let restored = resume_machine(&program, image, options.clone())
            .map_err(|error| format!("{error:?}"))?;
        assert_eq!(restored.current_depth(), reference_visible_depth(&restored));

        let next_target = machine.events.len().saturating_add(1);
        if let Some(exit) = machine.run_to_boundary(next_target) {
            assert!(matches!(exit, RunExit::Completed(_)));
            assert_eq!(machine.current_depth(), reference_visible_depth(&machine));
            break;
        }
    }
    assert!(observed_helper);
    Ok(())
}
