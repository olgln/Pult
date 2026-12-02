use super::{SESSION, load};
use crate::hooks::state::reduce::LATE_EVENT_MS;
use crate::hooks::state::{Env, HookInput, HookState, HookStatus, apply};
use HookStatus::*;

const T0: u64 = 1_700_000_000_000;

fn env(now_ms: u64) -> Env {
    Env {
        now_ms,
        pid: None,
        tmux_pane: None,
    }
}

/// An event of the fixture conversation with nothing else set.
fn ev(event: &str) -> HookInput {
    HookInput {
        session_id: SESSION.into(),
        event: event.into(),
        ..HookInput::default()
    }
}

/// A previous record in `status` since `T0`, with a tool, an error and two subagents.
fn prev(status: HookStatus) -> HookState {
    HookState {
        session_id: SESSION.into(),
        event: "Earlier".into(),
        status,
        status_since: T0,
        ts: T0,
        tool: Some("Bash".into()),
        detail: Some("ls".into()),
        error: Some("old error".into()),
        cwd: Some("/work/old".into()),
        pid: Some(100),
        tmux_pane: Some("%1".into()),
        subagents: 2,
        ended: true,
    }
}

/// Applies `input` to `previous` at `now`; panics when nothing changes.
fn applied(previous: Option<&HookState>, input: &HookInput, now: u64) -> HookState {
    apply(previous, input, &env(now)).expect("the event applies")
}

#[test]
fn every_applied_event_stamps_the_record() {
    let p = prev(Working);
    let next = applied(Some(&p), &ev("UserPromptSubmit"), T0 + 5);
    assert_eq!(next.event, "UserPromptSubmit");
    assert_eq!(next.ts, T0 + 5);
    assert!(!next.ended);
    assert_eq!(next.status_since, T0, "same status: since is kept");
    let next = applied(Some(&p), &ev("Stop"), T0 + 9);
    assert_eq!(next.status_since, T0 + 9, "status changed");
    let fresh = applied(None, &ev("UserPromptSubmit"), T0 + 7);
    assert_eq!(fresh.status_since, T0 + 7);
    assert_eq!(fresh.session_id, SESSION);
}

#[test]
fn surroundings_refresh_only_when_known() {
    let p = prev(Working);
    let kept = applied(Some(&p), &ev("Stop"), T0);
    assert_eq!(kept.cwd.as_deref(), Some("/work/old"));
    assert_eq!(kept.pid, Some(100));
    assert_eq!(kept.tmux_pane.as_deref(), Some("%1"));
    let input = HookInput {
        cwd: Some("/work/new".into()),
        ..ev("Stop")
    };
    let surroundings = Env {
        now_ms: T0,
        pid: Some(200),
        tmux_pane: Some("%9".into()),
    };
    let fresh = apply(Some(&p), &input, &surroundings).unwrap();
    assert_eq!(fresh.cwd.as_deref(), Some("/work/new"));
    assert_eq!(fresh.pid, Some(200));
    assert_eq!(fresh.tmux_pane.as_deref(), Some("%9"));
}

#[test]
fn a_record_of_another_conversation_is_ignored() {
    let other = HookState {
        session_id: "someone-else".into(),
        ..prev(Working)
    };
    let next = applied(Some(&other), &ev("SubagentStart"), T0 + 1);
    assert_eq!(next.session_id, SESSION);
    assert_eq!(next.subagents, 1);
    assert_eq!(next.cwd, None);
    assert_eq!(next.status_since, T0 + 1);
}

#[test]
fn session_start_resets_unless_compacting() {
    let startup = load("session_start_startup");
    let p = prev(Working);
    let next = applied(Some(&p), &startup, T0 + 1);
    assert_eq!((next.status, next.subagents), (Idle, 0));
    assert_eq!((next.tool, next.detail, next.error), (None, None, None));
    assert_eq!(next.cwd.as_deref(), Some("/work/demo"));
    let none = applied(None, &startup, T0 + 1);
    assert_eq!((none.status, none.subagents, none.tool), (Idle, 0, None));

    let compact = load("session_start_compact");
    let kept = applied(Some(&p), &compact, T0 + 1);
    assert_eq!(kept.status, Working);
    assert_eq!(kept.tool.as_deref(), Some("Bash"));
    assert_eq!(kept.detail.as_deref(), Some("ls"));
    assert_eq!(kept.error.as_deref(), Some("old error"));
    assert_eq!(kept.subagents, 2);
    assert_eq!(kept.event, "SessionStart");
    assert!(!kept.ended);
    assert_eq!(applied(None, &compact, T0).status, Idle);
}

#[test]
fn a_prompt_starts_work() {
    let next = applied(Some(&prev(Done)), &load("user_prompt_submit"), T0 + 1);
    assert_eq!(next.status, Working);
    assert_eq!((next.tool, next.detail, next.error), (None, None, None));
    assert_eq!(next.subagents, 2);
}

#[test]
fn tool_events_track_the_current_tool() {
    let p = prev(Working);
    let pre = applied(Some(&p), &load("pre_tool_use"), T0 + 1);
    assert_eq!(pre.status, Working);
    assert_eq!(pre.tool.as_deref(), Some("Bash"));
    assert_eq!(pre.detail.as_deref(), Some("cargo test --workspace"));
    assert_eq!(pre.error, None);
    for name in ["post_tool_use", "post_tool_use_failure"] {
        let post = applied(Some(&pre), &load(name), T0 + 2);
        assert_eq!(post.status, Working, "{name}");
        assert_eq!((post.tool, post.detail, post.error), (None, None, None));
    }
    let unnamed = applied(None, &ev("PreToolUse"), T0);
    assert_eq!(
        (unnamed.status, unnamed.tool, unnamed.detail),
        (Working, None, None)
    );
    let unknown = HookInput {
        tool_name: Some("TodoWrite".into()),
        ..ev("PreToolUse")
    };
    let next = applied(None, &unknown, T0);
    assert_eq!(
        (next.tool.as_deref(), next.detail),
        (Some("TodoWrite"), None)
    );
}

#[test]
fn subagent_tool_calls_change_nothing() {
    let p = prev(NeedsYou);
    assert_eq!(
        apply(Some(&p), &load("pre_tool_use_subagent"), &env(T0 + 9999)),
        None
    );
    for event in ["PostToolUse", "PostToolUseFailure"] {
        let input = HookInput {
            agent_id: Some("agent-1".into()),
            ..ev(event)
        };
        assert_eq!(apply(None, &input, &env(T0)), None, "{event}");
    }
}

#[test]
fn late_tool_events_do_not_undo_needs_you() {
    let p = prev(NeedsYou);
    let pre = load("pre_tool_use");
    let just_before = T0 + LATE_EVENT_MS - 1;
    assert_eq!(apply(Some(&p), &pre, &env(T0)), None);
    assert_eq!(apply(Some(&p), &pre, &env(just_before)), None);
    assert_eq!(
        apply(Some(&p), &pre, &env(T0 - 50)),
        None,
        "clock went back"
    );
    assert_eq!(applied(Some(&p), &pre, T0 + LATE_EVENT_MS).status, Working);
    let post = applied(Some(&p), &load("post_tool_use"), T0 + 1);
    assert_eq!(
        post.status, Working,
        "a Post after a permission answer is real"
    );
}

#[test]
fn late_tool_events_do_not_undo_done_or_error() {
    for status in [Done, Error] {
        let p = prev(status);
        for event in ["PreToolUse", "PostToolUse", "PostToolUseFailure"] {
            let input = ev(event);
            let early = T0 + LATE_EVENT_MS - 1;
            assert_eq!(
                apply(Some(&p), &input, &env(early)),
                None,
                "{status:?} {event}"
            );
            let late = applied(Some(&p), &input, T0 + LATE_EVENT_MS);
            assert_eq!(late.status, Working, "{status:?} {event}");
        }
    }
    for status in [Working, Idle] {
        assert_eq!(
            applied(Some(&prev(status)), &ev("PreToolUse"), T0).status,
            Working
        );
    }
}

#[test]
fn permission_requests_need_you() {
    let next = applied(Some(&prev(Working)), &load("permission_request"), T0 + 1);
    assert_eq!(next.status, NeedsYou);
    assert_eq!(next.tool.as_deref(), Some("WebFetch"));
    assert_eq!(
        next.detail.as_deref(),
        Some("https://example.com/docs/page")
    );
    assert_eq!(next.error, None);
    let from_subagent = HookInput {
        agent_id: Some("agent-1".into()),
        tool_name: Some("Bash".into()),
        ..ev("PermissionRequest")
    };
    let next = applied(None, &from_subagent, T0);
    assert_eq!(
        (next.status, next.tool.as_deref()),
        (NeedsYou, Some("Bash"))
    );
    let bare = applied(Some(&prev(Working)), &ev("PermissionRequest"), T0);
    assert_eq!((bare.tool, bare.detail), (None, None));
}

fn notification(kind: Option<&str>) -> HookInput {
    HookInput {
        notification_type: kind.map(str::to_string),
        ..ev("Notification")
    }
}

#[test]
fn some_notifications_need_you() {
    let next = applied(
        Some(&prev(Working)),
        &load("notification_permission"),
        T0 + 1,
    );
    assert_eq!(next.status, NeedsYou);
    assert_eq!(next.tool.as_deref(), Some("Bash"), "tool is kept");
    assert_eq!(next.detail.as_deref(), Some("ls"));
    for kind in [
        "permission_prompt",
        "elicitation_dialog",
        "elicitation_url_dialog",
    ] {
        assert_eq!(
            applied(None, &notification(Some(kind)), T0).status,
            NeedsYou,
            "{kind}"
        );
    }
}

#[test]
fn an_answered_question_resumes_work() {
    let p = prev(NeedsYou);
    let next = applied(Some(&p), &load("notification_elicitation_complete"), T0 + 1);
    assert_eq!(next.status, Working);
    assert_eq!(next.tool.as_deref(), Some("Bash"));
    let response = applied(Some(&p), &notification(Some("elicitation_response")), T0);
    assert_eq!(response.status, Working);
    for kind in ["elicitation_complete", "elicitation_response"] {
        let input = notification(Some(kind));
        assert_eq!(apply(Some(&prev(Done)), &input, &env(T0)), None, "{kind}");
        assert_eq!(apply(None, &input, &env(T0)), None, "{kind}");
    }
}

#[test]
fn other_notifications_change_nothing() {
    assert_eq!(
        apply(Some(&prev(Done)), &load("notification_idle"), &env(T0)),
        None
    );
    for kind in [
        Some("agent_needs_input"),
        Some("agent_completed"),
        Some("auth_success"),
        None,
    ] {
        assert_eq!(apply(None, &notification(kind), &env(T0)), None, "{kind:?}");
    }
}

#[test]
fn stop_is_done() {
    let next = applied(Some(&prev(Working)), &load("stop"), T0 + 1);
    assert_eq!(next.status, Done);
    assert_eq!((next.tool, next.detail, next.error), (None, None, None));
    assert_eq!(next.subagents, 2);
}

fn failure(error: Option<&str>, details: Option<&str>) -> HookInput {
    HookInput {
        error: error.map(str::to_string),
        error_details: details.map(str::to_string),
        ..ev("StopFailure")
    }
}

#[test]
fn a_failed_turn_is_an_error() {
    let next = applied(Some(&prev(Working)), &load("stop_failure"), T0 + 1);
    assert_eq!(next.status, Error);
    assert_eq!(
        next.error.as_deref(),
        Some("rate_limit: Too many requests, retry later")
    );
    assert_eq!((next.tool, next.detail), (None, None));
    let text = |e, d| applied(None, &failure(e, d), T0).error.unwrap();
    assert_eq!(text(Some("server_error"), None), "server_error");
    assert_eq!(text(None, None), "unknown");
    assert_eq!(text(None, Some("boom")), "unknown: boom");
    assert_eq!(text(Some(" \n "), None), "unknown");
    let long = text(Some("api_error"), Some(&"x".repeat(300)));
    assert_eq!(long.chars().count(), 201);
    assert!(long.starts_with("api_error: xxx") && long.ends_with('…'));
}

#[test]
fn subagents_are_counted_without_touching_the_status() {
    let p = prev(NeedsYou);
    let started = applied(Some(&p), &load("subagent_start"), T0 + 1);
    assert_eq!((started.status, started.subagents), (NeedsYou, 3));
    assert_eq!(started.tool.as_deref(), Some("Bash"));
    assert_eq!(started.status_since, T0);
    let stopped = applied(Some(&started), &load("subagent_stop"), T0 + 2);
    assert_eq!((stopped.status, stopped.subagents), (NeedsYou, 2));
    let none = applied(None, &ev("SubagentStart"), T0);
    assert_eq!((none.status, none.subagents), (Working, 1));
    let floor = applied(None, &ev("SubagentStop"), T0);
    assert_eq!((floor.status, floor.subagents), (Working, 0));
    let full = HookState {
        subagents: u32::MAX,
        ..prev(Working)
    };
    assert_eq!(
        applied(Some(&full), &ev("SubagentStart"), T0).subagents,
        u32::MAX
    );
}

#[test]
fn session_end_marks_the_record_ended() {
    let p = HookState {
        ended: false,
        ..prev(Done)
    };
    let ended = applied(Some(&p), &load("session_end"), T0 + 1);
    assert!(ended.ended);
    assert_eq!((ended.status, ended.subagents), (Done, 0));
    assert_eq!((&ended.tool, &ended.detail), (&None, &None));
    assert_eq!(ended.error.as_deref(), Some("old error"));
    let none = applied(None, &ev("SessionEnd"), T0);
    assert!(none.ended);
    assert_eq!(none.status, Idle);
    let again = applied(Some(&ended), &load("session_start_startup"), T0 + 2);
    assert!(!again.ended, "a later event clears ended");
}

#[test]
fn unknown_events_change_nothing() {
    for event in ["PreCompact", "Setup", "stop", "Whatever"] {
        assert_eq!(
            apply(Some(&prev(Working)), &ev(event), &env(T0)),
            None,
            "{event}"
        );
    }
}

#[test]
fn a_whole_turn() {
    let steps = [
        ("session_start_startup", Idle),
        ("user_prompt_submit", Working),
        ("pre_tool_use", Working),
        ("permission_request", NeedsYou),
        ("notification_permission", NeedsYou),
        ("post_tool_use", Working),
        ("subagent_start", Working),
        ("subagent_stop", Working),
        ("stop", Done),
        ("session_end", Done),
    ];
    let mut state: Option<HookState> = None;
    for (i, (name, status)) in steps.into_iter().enumerate() {
        let now = T0 + i as u64 * 10;
        let next = applied(state.as_ref(), &load(name), now);
        assert_eq!(next.status, status, "{name}");
        assert_eq!(next.ts, now);
        state = Some(next);
    }
    let last = state.unwrap();
    assert!(last.ended);
    assert_eq!(last.status_since, T0 + 80, "Done since the Stop");
    assert_eq!(last.cwd.as_deref(), Some("/work/demo"));
}
