//! Reading the word after `pult attach`, and resolving an id prefix against the rows.

use super::super::id::MAX_ID_LEN;
use super::*;
use crate::testing::session_name;

fn owned(name: &str) -> Result<AttachTarget, TargetError> {
    Ok(AttachTarget::Owned(session_name(name)))
}

fn conversation(word: &str) -> Result<AttachTarget, TargetError> {
    Ok(AttachTarget::Conversation(word.to_string()))
}

fn row(id: &str) -> Session {
    Session {
        id: id.to_string(),
        ..not_running()
    }
}

#[test]
fn digits_name_an_owned_session() {
    assert_eq!(AttachTarget::parse("3"), owned("pult-3"));
    assert_eq!(AttachTarget::parse("120"), owned("pult-120"));
    assert_eq!(AttachTarget::parse("999999999"), owned("pult-999999999"));
}

#[test]
fn other_plain_words_name_a_conversation() {
    // `pult-3` is only an id prefix (one that matches no real id): numbers come bare.
    for word in [
        ID,
        "0b5e",
        "abcd",
        "ab-1",
        "pult-3",
        &"x".repeat(MAX_ID_LEN),
    ] {
        assert_eq!(AttachTarget::parse(word), conversation(word), "{word}");
    }
}

#[test]
fn odd_words_are_rejected() {
    let too_long = "x".repeat(MAX_ID_LEN + 1);
    for word in [
        "",
        "0",
        "03",
        "1234567890",
        "abc",
        "-abc",
        "--resume",
        "a b c d",
        "abcd;",
        "../etc",
        "caf\u{e9}s",
        &too_long,
    ] {
        assert_eq!(
            AttachTarget::parse(word),
            Err(TargetError::Invalid),
            "{word:?}"
        );
    }
}

#[test]
fn an_exact_id_wins_over_longer_ids_it_prefixes() {
    let rows = [row("abcd-1"), row("abcd"), row("abcd-2")];
    assert_eq!(resolve_conversation("abcd", &rows), Ok(&rows[1]));
}

#[test]
fn a_unique_prefix_resolves() {
    let rows = [row("abcd-1"), row("ef01-2")];
    assert_eq!(resolve_conversation("ef01", &rows), Ok(&rows[1]));
    assert_eq!(resolve_conversation("abcd-1", &rows), Ok(&rows[0]));
}

#[test]
fn no_or_several_matches_are_errors() {
    let rows = [row("abcd-1"), row("abcd-2"), row("abcd-3"), row("ef01")];
    assert_eq!(
        resolve_conversation("abcd", &rows),
        Err(TargetError::Ambiguous(3))
    );
    assert_eq!(
        resolve_conversation("9999", &rows),
        Err(TargetError::NotFound)
    );
    assert_eq!(
        resolve_conversation("abcd", &[]),
        Err(TargetError::NotFound)
    );
}

#[test]
fn errors_read_as_short_sentences() {
    assert_eq!(
        TargetError::Invalid.to_string(),
        "Give a Pult session number (3 for pult-3) or a session id (at least 4 characters)."
    );
    assert_eq!(
        TargetError::NotFound.to_string(),
        "No session matches this id."
    );
    assert_eq!(
        TargetError::Ambiguous(2).to_string(),
        "2 sessions match this id; give more of it."
    );
    let err: &dyn std::error::Error = &TargetError::NotFound;
    assert!(err.source().is_none());
}
