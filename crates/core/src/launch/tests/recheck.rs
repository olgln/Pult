//! `recheck`: the second look right before starting never turns another answer into `Start`.

use super::super::decision::{elsewhere, unknown};
use super::*;
use crate::testing::session_name as name;

#[test]
fn recheck_keeps_start_while_still_startable() {
    assert_eq!(recheck(&start(), Some(&not_running())), start());
}

#[test]
fn recheck_follows_a_session_that_became_alive() {
    let fresh = alive(Place::Terminal, None);
    assert_eq!(
        recheck(&start(), Some(&fresh)),
        elsewhere(ElsewhereReason::OtherTerminal)
    );
    let fresh = alive(Place::Pult, Some("pult-2"));
    assert_eq!(
        recheck(&start(), Some(&fresh)),
        OpenAction::Attach {
            tmux_session: name("pult-2")
        }
    );
}

#[test]
fn recheck_of_a_vanished_session_is_unknown() {
    assert!(is_unknown(&recheck(&start(), None)));
}

#[test]
fn recheck_of_a_session_that_became_unknown_is_unknown() {
    let fresh = Session {
        liveness: SessionLiveness::Unknown,
        pids: vec![4242],
        ..not_running()
    };
    assert!(is_unknown(&recheck(&start(), Some(&fresh))));
}

#[test]
fn recheck_never_turns_another_decision_into_start() {
    let other_id = Session {
        id: "1f2e3d4c-0000-4000-8000-000000000001".to_string(),
        ..not_running()
    };
    assert!(is_unknown(&recheck(&start(), Some(&other_id))));
    let before = elsewhere(ElsewhereReason::OtherTerminal);
    assert!(is_unknown(&recheck(&before, Some(&not_running()))));
    let before = unknown("its process could not be confirmed.");
    assert!(is_unknown(&recheck(&before, Some(&not_running()))));
}
