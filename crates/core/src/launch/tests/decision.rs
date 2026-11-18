//! `open_action`: one test per row of the decision table, in its order; then the messages
//! and the JSON the UI reads.

use super::super::decision::{elsewhere, unknown};
use super::*;
use crate::testing::session_name as name;

#[test]
fn a_conflict_is_unknown_even_when_everything_else_says_start() {
    let session = Session {
        conflict: true,
        ..not_running()
    };
    assert!(is_unknown(&open_action(&session)));
    let session = Session {
        conflict: true,
        pids: vec![4242, 4243],
        ..alive(Place::Pult, Some("pult-1"))
    };
    assert!(is_unknown(&open_action(&session)));
}

#[test]
fn unknown_liveness_is_unknown() {
    let session = Session {
        liveness: SessionLiveness::Unknown,
        ..alive(Place::Pult, Some("pult-1"))
    };
    assert!(is_unknown(&open_action(&session)));
}

#[test]
fn alive_in_tmux_attaches() {
    for (place, tmux) in [(Place::Pult, "pult-1"), (Place::External, "work")] {
        assert_eq!(
            open_action(&alive(place, Some(tmux))),
            OpenAction::Attach {
                tmux_session: name(tmux)
            }
        );
    }
}

#[test]
fn alive_in_tmux_without_a_safe_name_is_unknown() {
    for place in [Place::Pult, Place::External] {
        for tmux in [None, Some("bad name"), Some("-t"), Some("a:b"), Some("")] {
            let action = open_action(&alive(place, tmux));
            assert!(is_unknown(&action), "{place:?} {tmux:?}: {action:?}");
        }
    }
}

#[test]
fn a_background_job_is_elsewhere() {
    let job = elsewhere(ElsewhereReason::BackgroundJob);
    assert_eq!(open_action(&alive(Place::Background, None)), job);
    let session = Session {
        kind: Some(ProcessKind::Background),
        ..alive(Place::Terminal, None)
    };
    assert_eq!(open_action(&session), job);
}

#[test]
fn a_plain_terminal_is_elsewhere() {
    assert_eq!(
        open_action(&alive(Place::Terminal, None)),
        elsewhere(ElsewhereReason::OtherTerminal)
    );
}

#[test]
fn alive_without_a_place_is_unknown() {
    let session = Session {
        place: None,
        ..alive(Place::Terminal, None)
    };
    assert!(is_unknown(&open_action(&session)));
}

#[test]
fn not_running_with_a_folder_starts() {
    assert_eq!(open_action(&not_running()), start());
}

#[test]
fn not_running_without_a_usable_folder_is_unknown() {
    for cwd in [None, Some(""), Some("acme-api")] {
        let session = Session {
            cwd: cwd.map(String::from),
            ..not_running()
        };
        assert!(is_unknown(&open_action(&session)), "{cwd:?}");
    }
}

#[test]
fn disagreeing_sources_are_unknown() {
    let rows = [
        Session {
            status: Status::Working,
            ..not_running()
        },
        Session {
            pids: vec![4242],
            ..not_running()
        },
        Session {
            place: Some(Place::Terminal),
            ..not_running()
        },
        Session {
            kind: Some(ProcessKind::Interactive),
            ..not_running()
        },
        Session {
            tmux_session: Some("pult-1".to_string()),
            ..not_running()
        },
        Session {
            status: Status::NotRunning,
            ..alive(Place::Pult, Some("pult-1"))
        },
        Session {
            pids: vec![],
            ..alive(Place::Terminal, None)
        },
    ];
    for row in rows {
        assert!(is_unknown(&open_action(&row)), "{row:?}");
    }
}

#[test]
fn not_running_with_an_unsafe_id_is_unknown() {
    let session = Session {
        id: "abc; rm -rf /".to_string(),
        ..not_running()
    };
    assert!(is_unknown(&open_action(&session)));
}

#[test]
fn messages_explain_elsewhere_and_unknown() {
    assert_eq!(
        elsewhere(ElsewhereReason::OtherTerminal)
            .message()
            .as_deref(),
        Some("Open in another terminal. Exit it there to open it here.")
    );
    assert_eq!(
        elsewhere(ElsewhereReason::BackgroundJob)
            .message()
            .as_deref(),
        Some("Background job \u{2014} open it from claude (agents view).")
    );
    assert_eq!(
        unknown("its process could not be confirmed.")
            .message()
            .as_deref(),
        Some(
            "Pult cannot tell whether this session is running: its process could not be confirmed."
        )
    );
    assert_eq!(start().message(), None);
    let attach = OpenAction::Attach {
        tmux_session: name("pult-1"),
    };
    assert_eq!(attach.message(), None);
}

#[test]
fn serializes_as_a_tagged_object() {
    let cases = [
        (
            OpenAction::Attach {
                tmux_session: name("pult-1"),
            },
            r#"{"action":"attach","tmuxSession":"pult-1"}"#,
        ),
        (
            elsewhere(ElsewhereReason::OtherTerminal),
            r#"{"action":"elsewhere","reason":"other_terminal"}"#,
        ),
        (
            elsewhere(ElsewhereReason::BackgroundJob),
            r#"{"action":"elsewhere","reason":"background_job"}"#,
        ),
        (
            start(),
            r#"{"action":"start","sessionId":"0b5e6c1a-7d2f-4e88-9a10-3c4d5e6f7a8b","cwd":"/home/dev/acme-api"}"#,
        ),
        (
            unknown("its tmux session is not known."),
            r#"{"action":"unknown","why":"its tmux session is not known."}"#,
        ),
    ];
    for (action, json) in cases {
        assert_eq!(serde_json::to_string(&action).unwrap(), json);
    }
}
