//! Hook event names: each reads back, anything else is unknown.

use super::*;

#[test]
fn every_event_reads_back_from_its_name() {
    for event in HookEvent::ALL {
        assert_eq!(HookEvent::parse(event.as_str()), Some(event), "{event:?}");
    }
}

#[test]
fn names_are_claude_codes_in_registration_order() {
    assert_eq!(
        HookEvent::ALL.map(HookEvent::as_str),
        [
            "SessionStart",
            "UserPromptSubmit",
            "PreToolUse",
            "PostToolUse",
            "PostToolUseFailure",
            "PermissionRequest",
            "Notification",
            "Stop",
            "StopFailure",
            "SubagentStart",
            "SubagentStop",
            "SessionEnd",
        ]
    );
}

#[test]
fn other_names_are_unknown() {
    for name in [
        "",
        "PreCompact",
        "sessionstart",
        "Stop ",
        " Stop",
        "SessionStart\n",
    ] {
        assert_eq!(HookEvent::parse(name), None, "{name:?}");
    }
}
