use super::{SESSION, load, raw};
use crate::hooks::state::HookInput;
use crate::hooks::state::input::is_safe_session_id;
use serde_json::json;

#[test]
fn parses_a_tool_call() {
    let input = load("pre_tool_use");
    assert_eq!(input.session_id, SESSION);
    assert_eq!(input.event, "PreToolUse");
    assert_eq!(input.cwd.as_deref(), Some("/work/demo"));
    assert_eq!(input.tool_name.as_deref(), Some("Bash"));
    assert_eq!(
        input.tool_input.as_ref().and_then(|v| v.get("command")),
        Some(&json!("cargo   test\n  --workspace"))
    );
    assert_eq!(input.agent_id, None);
    assert_eq!(input.notification_type, None);
}

#[test]
fn parses_every_event_fixture() {
    let cases = [
        ("session_start_startup", "SessionStart"),
        ("session_start_compact", "SessionStart"),
        ("user_prompt_submit", "UserPromptSubmit"),
        ("pre_tool_use_edit", "PreToolUse"),
        ("pre_tool_use_subagent", "PreToolUse"),
        ("post_tool_use", "PostToolUse"),
        ("post_tool_use_failure", "PostToolUseFailure"),
        ("permission_request", "PermissionRequest"),
        ("notification_permission", "Notification"),
        ("notification_idle", "Notification"),
        ("notification_elicitation_complete", "Notification"),
        ("stop", "Stop"),
        ("stop_failure", "StopFailure"),
        ("subagent_start", "SubagentStart"),
        ("subagent_stop", "SubagentStop"),
        ("session_end", "SessionEnd"),
    ];
    for (name, event) in cases {
        let input = load(name);
        assert_eq!(input.event, event, "{name}");
        assert_eq!(input.session_id, SESSION, "{name}");
    }
}

#[test]
fn reads_the_event_specific_fields() {
    assert_eq!(
        load("session_start_compact").source.as_deref(),
        Some("compact")
    );
    assert_eq!(
        load("notification_permission").notification_type.as_deref(),
        Some("permission_prompt")
    );
    let failure = load("stop_failure");
    assert_eq!(failure.error.as_deref(), Some("rate_limit"));
    assert_eq!(
        failure.error_details.as_deref(),
        Some("Too many requests,\n  retry later")
    );
    assert_eq!(
        load("pre_tool_use_subagent").agent_id.as_deref(),
        Some("agent-demo-1")
    );
    assert_eq!(
        load("session_end").reason.as_deref(),
        Some("prompt_input_exit")
    );
}

#[test]
fn never_keeps_prompts_messages_results_or_the_transcript_path() {
    for name in [
        "user_prompt_submit",
        "post_tool_use",
        "notification_permission",
        "stop",
        "stop_failure",
        "subagent_stop",
    ] {
        let kept = format!("{:?}", load(name));
        assert!(!kept.contains("SECRET"), "{name} kept a secret: {kept}");
        assert!(!kept.contains(".transcripts"), "{name} kept the transcript");
    }
}

#[test]
fn wrong_types_and_empty_strings_read_as_absent() {
    let input = load("wrong_types");
    assert_eq!(
        input,
        HookInput {
            session_id: "demo_session-1".into(),
            event: "PreToolUse".into(),
            ..HookInput::default()
        }
    );
}

#[test]
fn refuses_what_is_not_a_hook_input() {
    for bad in [
        "",
        "not json",
        "[1, 2]",
        "\"text\"",
        "null",
        r#"{"hook_event_name": "Stop"}"#,
        r#"{"session_id": "abc"}"#,
        r#"{"session_id": "", "hook_event_name": "Stop"}"#,
        r#"{"session_id": "abc", "hook_event_name": ""}"#,
        r#"{"session_id": 42, "hook_event_name": "Stop"}"#,
        r#"{"session_id": "abc", "hook_event_name": 1}"#,
        r#"{"session_id": "../../etc", "hook_event_name": "Stop"}"#,
    ] {
        assert_eq!(HookInput::parse(bad), None, "{bad:?}");
    }
    assert!(HookInput::parse(&raw("stop")).is_some());
}

#[test]
fn session_ids_must_be_safe_file_names() {
    assert!(is_safe_session_id(SESSION));
    assert!(is_safe_session_id("a"));
    assert!(is_safe_session_id("Demo_1-x"));
    assert!(is_safe_session_id(&"a".repeat(128)));
    for bad in [
        "", "..", "a/b", "a\\b", "a.json", "a b", "a\nb", "é", "a\0b", "~", "a:b",
    ] {
        assert!(!is_safe_session_id(bad), "{bad:?}");
    }
    assert!(!is_safe_session_id(&"a".repeat(129)));
}
