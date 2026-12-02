//! Which session ids are plain.

use super::super::id::MAX_ID_LEN;
use super::*;

#[test]
fn plain_ids_are_valid() {
    for id in [ID, "a", "ABC-123", &"x".repeat(MAX_ID_LEN)] {
        assert!(is_valid_id(id), "{id}");
    }
}

#[test]
fn unsafe_ids_are_rejected() {
    let too_long = "x".repeat(MAX_ID_LEN + 1);
    for id in [
        "",
        "two words",
        " leading",
        "a;b",
        "a&&b",
        "$(id)",
        "../etc",
        "a_b",
        "a.b",
        "--resume",
        "--flag",
        "-r",
        "-",
        "line\nbreak",
        "caf\u{e9}",
        &too_long,
    ] {
        assert!(!is_valid_id(id), "{id:?}");
        assert_eq!(start_argv(id), None, "{id:?}");
    }
}
