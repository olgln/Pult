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

#[test]
fn owned_numbers_are_read_from_owned_form_names_only() {
    for (raw, number) in [
        ("pult-1", 1),
        ("pult-42", 42),
        ("pult-007", 7),
        ("pult-0", 0),
        ("pult-18446744073709551615", u64::MAX),
    ] {
        assert_eq!(SessionName::owned_number(raw), Some(number), "{raw:?}");
    }
    for raw in [
        "pult-",
        "pult-x",
        "pult-1a",
        "pult-+5",
        "pult--1",
        "pult- 1",
        "pult-18446744073709551616",
        "claude",
        "1",
        "xpult-1",
    ] {
        assert_eq!(SessionName::owned_number(raw), None, "{raw:?}");
    }
}

#[test]
fn a_session_name_serializes_as_its_text() {
    assert_eq!(
        serde_json::to_value(name("pult-3")).unwrap(),
        serde_json::json!("pult-3")
    );
}
