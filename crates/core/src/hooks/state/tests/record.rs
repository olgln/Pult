use crate::hooks::state::{HookState, HookStatus};

fn full() -> HookState {
    HookState {
        session_id: "demo-1".into(),
        event: "PreToolUse".into(),
        status: HookStatus::Working,
        status_since: 1_700_000_000_000,
        ts: 1_700_000_001_000,
        tool: Some("Bash".into()),
        detail: Some("cargo test".into()),
        error: None,
        cwd: Some("/work/demo".into()),
        pid: Some(4242),
        tmux_pane: Some("%7".into()),
        subagents: 2,
        ended: false,
    }
}

#[test]
fn round_trips_through_json() {
    let state = full();
    assert_eq!(HookState::from_json(&state.to_json()), Some(state.clone()));
    let errored = HookState {
        status: HookStatus::Error,
        error: Some("rate_limit".into()),
        ended: true,
        ..state
    };
    assert_eq!(HookState::from_json(&errored.to_json()), Some(errored));
}

#[test]
fn statuses_are_snake_case() {
    let json = |status| HookState { status, ..full() }.to_json();
    for (status, text) in [
        (HookStatus::Working, "working"),
        (HookStatus::NeedsYou, "needs_you"),
        (HookStatus::Done, "done"),
        (HookStatus::Idle, "idle"),
        (HookStatus::Error, "error"),
    ] {
        assert!(
            json(status).contains(&format!(r#""status":"{text}""#)),
            "{text}"
        );
    }
}

#[test]
fn only_session_id_and_status_are_required() {
    let state = HookState::from_json(r#"{"session_id": "demo-1", "status": "done"}"#).unwrap();
    assert_eq!(
        state,
        HookState {
            session_id: "demo-1".into(),
            event: String::new(),
            status: HookStatus::Done,
            status_since: 0,
            ts: 0,
            tool: None,
            detail: None,
            error: None,
            cwd: None,
            pid: None,
            tmux_pane: None,
            subagents: 0,
            ended: false,
        }
    );
}

#[test]
fn unknown_fields_are_ignored() {
    let state =
        HookState::from_json(r#"{"session_id": "s", "status": "idle", "future": {"x": 1}}"#);
    assert_eq!(state.map(|s| s.status), Some(HookStatus::Idle));
}

#[test]
fn refuses_what_is_not_a_record() {
    for bad in [
        "",
        "[]",
        "not json",
        r#"{"status": "idle"}"#,
        r#"{"session_id": "s"}"#,
        r#"{"session_id": "s", "status": "sleeping"}"#,
    ] {
        assert_eq!(HookState::from_json(bad), None, "{bad:?}");
    }
}
