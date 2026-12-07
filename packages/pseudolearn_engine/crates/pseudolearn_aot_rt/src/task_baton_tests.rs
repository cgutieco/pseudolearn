use super::{Baton, Turn};
use std::sync::Arc;
use std::sync::mpsc;
use std::time::Duration;

const MAIN_TASK: u64 = 0;
const FIRST_TASK: u64 = 1;
const SECOND_TASK: u64 = 2;

#[test]
fn the_main_task_holds_a_fresh_baton() {
    let baton = Baton::default();
    assert!(baton.holds(MAIN_TASK));
    assert!(!baton.holds(FIRST_TASK));
}

#[test]
fn handing_the_baton_moves_ownership_to_the_receiver_only() {
    let baton = Baton::default();
    baton.hand_to(FIRST_TASK);
    assert!(baton.holds(FIRST_TASK));
    assert!(!baton.holds(MAIN_TASK));
    assert!(!baton.holds(SECOND_TASK));
}

#[test]
fn the_holder_runs_without_waiting() {
    let baton = Baton::default();
    baton.hand_to(FIRST_TASK);
    assert_eq!(baton.wait_for(FIRST_TASK), Turn::Run);
}

#[test]
fn a_dismissed_task_exits_without_taking_the_baton() {
    let baton = Baton::default();
    baton.hand_to(SECOND_TASK);
    baton.dismiss(FIRST_TASK);
    assert_eq!(baton.wait_for(FIRST_TASK), Turn::Exit);
    assert!(baton.holds(SECOND_TASK));
    assert!(!baton.holds(FIRST_TASK));
}

#[test]
fn a_dismissal_is_consumed_by_the_first_wait() {
    let baton = Baton::default();
    baton.dismiss(FIRST_TASK);
    assert_eq!(baton.wait_for(FIRST_TASK), Turn::Exit);
    baton.hand_to(FIRST_TASK);
    assert_eq!(baton.wait_for(FIRST_TASK), Turn::Run);
}

#[test]
fn a_dismissal_wins_over_holding_the_baton() {
    let baton = Baton::default();
    baton.hand_to(FIRST_TASK);
    baton.dismiss(FIRST_TASK);
    assert_eq!(baton.wait_for(FIRST_TASK), Turn::Exit);
}

#[test]
fn a_waiting_thread_wakes_when_the_baton_reaches_it() {
    let baton = Arc::new(Baton::default());
    let waiter = Arc::clone(&baton);
    let (sender, receiver) = mpsc::channel();
    let thread = std::thread::spawn(move || {
        let turn = waiter.wait_for(FIRST_TASK);
        let held = waiter.holds(FIRST_TASK);
        sender.send((turn, held)).is_ok()
    });
    assert!(receiver.recv_timeout(Duration::from_millis(50)).is_err());
    baton.hand_to(FIRST_TASK);
    assert_eq!(
        receiver.recv_timeout(Duration::from_secs(10)),
        Ok((Turn::Run, true))
    );
    assert!(thread.join().is_ok_and(|sent| sent));
}
