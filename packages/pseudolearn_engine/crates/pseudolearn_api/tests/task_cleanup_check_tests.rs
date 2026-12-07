#[path = "task_cleanup/programs.rs"]
mod programs;

use pseudolearn_api::{ExecuteRequest, execute_program};
use serde_json::json;

fn output_of(program: String) -> Result<String, String> {
    let response = execute_program(&ExecuteRequest {
        program,
        profile: "es".to_owned(),
        ..Default::default()
    });
    if response.termination.get("kind") != Some(&json!("completed")) {
        return Err(format!("{response:?}"));
    }
    Ok(response.output)
}

#[test]
fn a_cancelled_task_finishes_the_cleanup_body_it_was_running_when_returning() {
    let program = programs::cancelled_by_slow_sibling(programs::RETURNING_BODY);
    assert_eq!(
        output_of(program),
        Ok("body-start\nbody-end\nfailed1\n".to_owned())
    );
}

#[test]
fn a_cancelled_task_stops_after_the_loop_body_cleanup_and_runs_outer_cleanups_once() {
    let program = programs::cancelled_by_slow_sibling(programs::LOOP_BODY);
    assert_eq!(
        output_of(program),
        Ok("body-start\nbody-end\nouter\nfailed1\n".to_owned())
    );
}

#[test]
fn an_uncancelled_task_continues_past_every_cleanup_check() {
    let program = programs::alone(programs::LOOP_BODY);
    let expected = "body-start\nbody-end\n".repeat(2) + "after\nouter\nnone\n";
    assert_eq!(output_of(program), Ok(expected));
}

#[test]
fn an_uncancelled_task_runs_its_returning_cleanup_body_once() {
    let program = programs::alone(programs::RETURNING_BODY);
    assert_eq!(
        output_of(program),
        Ok("body-start\nbody-end\nnone\n".to_owned())
    );
}

#[test]
fn a_cancelled_task_finishes_its_cleanup_body_while_another_task_is_ready() {
    let program = programs::cancelled_beside_a_busy_task(programs::RETURNING_BODY);
    assert_eq!(
        output_of(program),
        Ok("body-start\nbody-end\nfailed1\nbusy\nnone\n".to_owned())
    );
}

#[test]
fn a_task_cancelled_while_printing_a_collection_runs_its_pending_cleanup() {
    let program = programs::cancelled_while_printing(&programs::Printing::Pending);
    assert_eq!(output_of(program), Ok("cleanup\nfailed1\n".to_owned()));
}

#[test]
fn a_task_cancelled_while_printing_a_collection_does_not_repeat_a_closed_cleanup() {
    let program = programs::cancelled_while_printing(&programs::Printing::Closed);
    assert_eq!(output_of(program), Ok("cleanup\nfailed1\n".to_owned()));
}

#[test]
fn a_task_cancelled_while_its_cleanup_prints_a_collection_finishes_that_cleanup() {
    let program = programs::cancelled_while_printing(&programs::Printing::Within);
    assert_eq!(output_of(program), Ok("[1, 2]\nend\nfailed1\n".to_owned()));
}
