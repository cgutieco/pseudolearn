use super::RetentionLedger;
use pseudolearn_abi::Handle;

#[test]
fn retains_and_releases_entries_by_owner_base() {
    let mut ledger = RetentionLedger::default();
    assert_eq!(ledger.handles().count(), 0);
    assert!(ledger.retain(0, 0).is_ok());
    assert_eq!(ledger.handles().count(), 0);
    assert!(ledger.retain(1, 10).is_ok());
    assert!(ledger.retain(3, 30).is_ok());
    assert!(ledger.retain(1, 11).is_ok());
    assert!(ledger.retain(2, 20).is_ok());
    ledger.release_from(5);
    assert_eq!(ledger.handles().count(), 4);
    ledger.release_from(2);
    let remaining: Vec<Handle> = ledger.handles().collect();
    assert_eq!(remaining, vec![Handle(10), Handle(11)]);
    ledger.release_from(0);
    assert_eq!(ledger.handles().count(), 0);
}
