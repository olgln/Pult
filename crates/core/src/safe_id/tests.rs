//! Which ids are safe as a file name and a key.

use super::{MAX_ID_BYTES, is_safe_id};

#[test]
fn plain_ids_are_safe() {
    for id in [
        "a",
        "Demo_1-x",
        "11111111-0000-4000-8000-000000000001",
        "under_score-and-dash",
    ] {
        assert!(is_safe_id(id), "{id}");
    }
    assert!(is_safe_id(&"a".repeat(MAX_ID_BYTES)));
}

#[test]
fn anything_else_is_refused() {
    for bad in [
        "", "..", "../up", "a/b", "a\\b", "a.json", "a b", "a\nb", "é", "ид", "a\0b", "~", "a:b",
    ] {
        assert!(!is_safe_id(bad), "{bad:?}");
    }
    assert!(!is_safe_id(&"a".repeat(MAX_ID_BYTES + 1)));
    // The limit is in bytes: 64 two-byte letters are 128 bytes, but not ASCII anyway.
    assert!(!is_safe_id(&"é".repeat(MAX_ID_BYTES / 2)));
}
