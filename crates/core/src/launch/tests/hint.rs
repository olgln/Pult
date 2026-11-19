//! The `pult attach …` command for a row, and that it reads back as the matching target.

use super::*;
use crate::testing::session_name;

/// The last word of a hint, read back.
fn read_back(hint: &str) -> AttachTarget {
    let word = hint.rsplit(' ').next().unwrap();
    AttachTarget::parse(word).unwrap()
}

#[test]
fn a_session_in_an_owned_tmux_session_gets_its_number() {
    let hint = attach_hint(&alive(Place::Pult, Some("pult-7"))).unwrap();
    assert_eq!(hint, "pult attach 7");
    assert_eq!(
        read_back(&hint),
        AttachTarget::Owned(session_name("pult-7"))
    );
}

#[test]
fn other_sessions_get_their_id() {
    let odd_owned = ["pult-07", "pult-x", "work"].map(|t| alive(Place::Pult, Some(t)));
    let rows = [
        not_running(),
        alive(Place::External, Some("work")),
        alive(Place::Pult, None),
    ];
    for row in odd_owned.iter().chain(&rows) {
        let hint = attach_hint(row).unwrap();
        assert_eq!(hint, format!("pult attach {ID}"), "{row:?}");
        assert_eq!(read_back(&hint), AttachTarget::Conversation(ID.to_string()));
    }
}

#[test]
fn terminal_and_background_sessions_get_no_hint() {
    let background_kind = Session {
        kind: Some(ProcessKind::Background),
        ..alive(Place::Pult, Some("pult-2"))
    };
    for row in [
        alive(Place::Terminal, None),
        alive(Place::Background, None),
        background_kind,
    ] {
        assert_eq!(attach_hint(&row), None, "{row:?}");
    }
}

#[test]
fn an_id_that_does_not_read_back_gets_no_hint() {
    for id in ["", "abc", "12345678", "a b", "--resume"] {
        let row = Session {
            id: id.to_string(),
            ..alive(Place::External, Some("work"))
        };
        assert_eq!(attach_hint(&row), None, "{id:?}");
    }
    // An owned session still gets its number when the id is odd.
    let row = Session {
        id: "a b".to_string(),
        ..alive(Place::Pult, Some("pult-4"))
    };
    assert_eq!(attach_hint(&row).as_deref(), Some("pult attach 4"));
}
