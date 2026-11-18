//! Session names: which are accepted, and their exact-match targets.

use super::*;

#[test]
fn accepts_plain_session_names() {
    for ok in [
        "pult-1",
        "pult-dev",
        "claude",
        "a",
        "A_b-9",
        &"x".repeat(64),
    ] {
        assert_eq!(SessionName::new(ok).unwrap().as_str(), ok);
    }
}

#[test]
fn rejects_unsafe_session_names() {
    let long = "x".repeat(65);
    for bad in [
        "", "-t", "a:b", "a.b", "a b", "=a", "$1", "@1", "%1", "#{x}", "a;b", "имя", &long,
    ] {
        assert_eq!(
            SessionName::new(bad),
            Err(TmuxError::InvalidName(bad.to_string())),
            "{bad:?}"
        );
    }
}

#[test]
fn targets_are_exact_matches() {
    let n = name("pult-dev");
    assert_eq!(n.target(), "=pult-dev");
    assert_eq!(n.window_target(), "=pult-dev:");
    assert_eq!(n.to_string(), "pult-dev");
}
