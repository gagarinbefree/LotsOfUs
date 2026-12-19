//! Raw in-memory journal behavior.
use lotsofus_core::{Insert, MemoryArchive};

const ALICE: [u8; 32] = [1; 32];
const BOB: [u8; 32] = [2; 32];

/// Read separate journals in reverse order after replay.
/// Report any failed assertion to the test runner without returning a value.
#[test]
fn independent_journals_can_be_replayed_newest_first_without_local_state() {
    let mut archive = MemoryArchive::default();
    archive.insert(ALICE, 3, b"a3");
    archive.insert(BOB, 1, b"b1");
    archive.insert(ALICE, 1, b"a1");
    archive.insert(ALICE, 3, b"a3");
    archive.insert(ALICE, 2, b"a2");

    assert_eq!(archive.newest(ALICE, 2), [b"a3", b"a2"]);
    assert_eq!(archive.newest(ALICE, 10), [b"a3", b"a2", b"a1"]);
    assert_eq!(archive.newest(BOB, 10), [b"b1"]);
    assert!(archive.newest(BOB, 0).is_empty());
    assert!(archive.newest([3; 32], 1).is_empty());
}

/// Preserve the accepted bytes when another version arrives.
/// Report any failed assertion to the test runner without returning a value.
#[test]
fn conflicting_bytes_never_overwrite_an_existing_block() {
    let mut archive = MemoryArchive::default();
    assert_eq!(archive.insert(ALICE, 1, b"first"), Insert::Stored);
    assert_eq!(archive.insert(ALICE, 1, b"first"), Insert::Duplicate);
    assert_eq!(archive.insert(ALICE, 1, b"other"), Insert::Conflict);
    assert_eq!(archive.newest(ALICE, 10), [b"first"]);
}
