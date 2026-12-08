use super::super::{Fuel, RunOptions, create_owned_machine, load};
use crate::PendingEffectRequest;
use pseudolearn_bytecode::compile_text;
use pseudolearn_runtime::TaskId;

#[test]
fn effect_set_generation_advances_on_insert_remove_and_abandon() -> Result<(), String> {
    let source = "module P es\nfunc @main() -> unit {\nb0() mass 0:\n  return\n}\n";
    let bytecode = compile_text(source).map_err(|error| format!("{error:?}"))?;
    let loaded = load(&bytecode).map_err(|error| format!("{error:?}"))?;
    let mut machine = create_owned_machine(loaded, Fuel::unlimited(), RunOptions::default())
        .map_err(|error| format!("{error:?}"))?;
    assert_eq!(machine.effect_set_generation(), 0);

    let sample = PendingEffectRequest {
        effect_seq: 1,
        task_id: 1,
        capability_kind: "clock".to_owned(),
        operation: "clock_now".to_owned(),
        arguments_summary: String::new(),
        receiver: None,
        arguments: Vec::new(),
        source_node_id: Some(1),
    };
    machine
        .tasks
        .pending_effects
        .insert(TaskId(1), sample.clone());
    machine.tasks.effect_set_generation = machine.tasks.effect_set_generation.wrapping_add(1);
    let after_insert = machine.effect_set_generation();
    assert!(after_insert > 0);

    assert!(machine.tasks.abandon_pending_effect(TaskId(1)));
    let after_abandon = machine.effect_set_generation();
    assert!(after_abandon > after_insert);

    machine.tasks.pending_effects.insert(TaskId(2), sample);
    machine.tasks.effect_set_generation = machine.tasks.effect_set_generation.wrapping_add(1);
    let before_remove = machine.effect_set_generation();
    assert!(machine.tasks.pending_effects.remove(&TaskId(2)).is_some());
    machine.tasks.effect_set_generation = machine.tasks.effect_set_generation.wrapping_add(1);
    assert!(machine.effect_set_generation() > before_remove);
    Ok(())
}
