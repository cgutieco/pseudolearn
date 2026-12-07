#![cfg(feature = "native")]

#[path = "native_access/support.rs"]
mod support;

#[path = "task_cleanup/programs.rs"]
mod programs;

#[test]
fn cancellation_inside_cleanup_bodies_matches_the_vm() -> Result<(), String> {
    for spin in [programs::RETURNING_BODY, programs::LOOP_BODY] {
        support::compare(&programs::cancelled_by_slow_sibling(spin))?;
        support::compare(&programs::alone(spin))?;
    }
    Ok(())
}

#[test]
fn cancellation_beside_a_ready_task_matches_the_vm() -> Result<(), String> {
    for spin in [programs::RETURNING_BODY, programs::LOOP_BODY] {
        support::compare(&programs::cancelled_beside_a_busy_task(spin))?;
    }
    Ok(())
}

#[test]
fn cancellation_while_printing_a_collection_matches_the_vm() -> Result<(), String> {
    for printing in [
        programs::Printing::Pending,
        programs::Printing::Closed,
        programs::Printing::Within,
    ] {
        support::compare(&programs::cancelled_while_printing(&printing))?;
    }
    Ok(())
}
