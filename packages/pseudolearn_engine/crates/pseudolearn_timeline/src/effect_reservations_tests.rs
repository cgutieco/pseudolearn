use super::ReservationSync;
use pseudolearn_bytecode::compile_text;
use pseudolearn_runtime::{EffectSession, ExecutionIdentity};
use pseudolearn_vm::{Fuel, RunOptions, create_machine, load};
use std::collections::BTreeMap;

fn identity() -> ExecutionIdentity {
    ExecutionIdentity {
        limits: BTreeMap::new(),
        source_digest: String::new(),
        package_graph_digest: String::new(),
        profile: "es".to_owned(),
        seed: 7,
        statement_limit: None,
    }
}

#[test]
fn reservation_sync_skips_unchanged_generation_and_resyncs_on_invalidate() -> Result<(), String> {
    let source = "module P es\nfunc @main() -> unit {\nb0() mass 0:\n  return\n}\n";
    let bytecode = compile_text(source).map_err(|error| format!("{error:?}"))?;
    let loaded = load(&bytecode).map_err(|error| format!("{error:?}"))?;
    let machine = create_machine(&loaded, Fuel::unlimited(), RunOptions::default())
        .map_err(|error| format!("{error:?}"))?;
    let mut session = EffectSession::new(identity(), 1024 * 1024);
    let mut sync = ReservationSync::default();

    sync.sync(&mut session, &machine)
        .map_err(|error| format!("{error:?}"))?;
    assert_eq!(sync.last_generation, Some(machine.effect_set_generation()));
    sync.sync(&mut session, &machine)
        .map_err(|error| format!("{error:?}"))?;

    sync.invalidate();
    assert_eq!(sync.last_generation, None);
    sync.sync(&mut session, &machine)
        .map_err(|error| format!("{error:?}"))?;
    assert_eq!(sync.last_generation, Some(machine.effect_set_generation()));
    Ok(())
}
