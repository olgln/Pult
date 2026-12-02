use serde_json::{Value, json};

use super::{foreign, keys};
use crate::hooks::HookEvent;
use crate::hooks::settings::edit::TIMEOUT_SECS;
use crate::hooks::settings::*;

fn pult_handler() -> Value {
    json!({ "type": "command", "command": HOOK_COMMAND, "timeout": 5, "async": true })
}

fn foreign_group() -> Value {
    json!({ "matcher": "Bash", "hooks": [{ "type": "command", "command": "guard.sh" }] })
}

#[test]
fn install_then_uninstall_gives_back_the_original_byte_for_byte() {
    let (text, original) = foreign();
    assert_eq!(render(&original), text, "the fixture is in render format");
    let installed_value = install(&original).unwrap();
    assert_ne!(installed_value, original);
    let back = uninstall(&installed_value).unwrap();
    assert_eq!(back, original);
    assert_eq!(render(&back), text);
}

#[test]
fn install_appends_after_foreign_groups_and_keeps_key_order() {
    let (_, original) = foreign();
    let value = install(&original).unwrap();
    assert_eq!(keys(&value), keys(&original));
    let hooks = &value["hooks"];
    assert_eq!(
        keys(hooks),
        [
            "PreToolUse",
            "Stop",
            "PreCompact",
            "Notification",
            "SessionStart",
            "UserPromptSubmit",
            "PostToolUse",
            "PostToolUseFailure",
            "PermissionRequest",
            "StopFailure",
            "SubagentStart",
            "SubagentStop",
            "SessionEnd",
        ]
    );
    assert_eq!(hooks["PreToolUse"][0], original["hooks"]["PreToolUse"][0]);
    assert_eq!(hooks["PreToolUse"][1], group(HookEvent::PreToolUse));
    assert_eq!(hooks["Stop"][0], original["hooks"]["Stop"][0]);
    assert_eq!(hooks["Stop"][1], group(HookEvent::Stop));
    assert_eq!(
        hooks["Notification"][0],
        json!({ "matcher": "idle", "hooks": [] })
    );
    assert_eq!(hooks["Notification"][1], group(HookEvent::Notification));
    assert_eq!(
        hooks["PreCompact"],
        json!([]),
        "events Pult does not use stay"
    );
    assert_eq!(hooks["SessionEnd"], json!([group(HookEvent::SessionEnd)]));
    for key in keys(&original).into_iter().filter(|key| *key != "hooks") {
        assert_eq!(value[key], original[key], "{key} untouched");
    }
}

#[test]
fn pult_group_shape() {
    assert_eq!(group(HookEvent::Stop), json!({ "hooks": [pult_handler()] }));
    assert_eq!(
        group(HookEvent::SessionStart),
        json!({ "hooks": [{ "type": "command", "command": HOOK_COMMAND, "timeout": 5 }] })
    );
    assert_eq!(TIMEOUT_SECS, 5);
    assert_eq!(HOOK_COMMAND, "~/.pult/bin/pult hook");
}

#[test]
fn install_is_idempotent() {
    let (_, original) = foreign();
    let once = install(&original).unwrap();
    let twice = install(&once).unwrap();
    assert_eq!(twice, once);
    assert_eq!(render(&twice), render(&once));
}

#[test]
fn install_into_empty_settings_creates_every_event_in_order() {
    let value = install(&json!({ "model": "m" })).unwrap();
    assert_eq!(keys(&value), ["model", "hooks"]);
    assert_eq!(keys(&value["hooks"]), EVENTS.map(HookEvent::as_str));
    for event in EVENTS {
        assert_eq!(value["hooks"][event.as_str()], json!([group(event)]));
    }
    assert_eq!(installed(&value), Installed::All);
    let again = install(&value).unwrap();
    assert_eq!(render(&again), render(&value));
}

#[test]
fn install_replaces_an_outdated_entry_in_place() {
    let settings = json!({
        "hooks": {
            "Stop": [
                { "hooks": [{ "type": "command", "command": "  ~/.pult/bin/pult hook ", "timeout": 30 }] },
                foreign_group(),
            ],
            "SessionStart": [{ "hooks": [{ "type": "command", "command": HOOK_COMMAND }] }],
        },
        "after": true,
    });
    let value = install(&settings).unwrap();
    assert_eq!(keys(&value), ["hooks", "after"]);
    assert_eq!(&keys(&value["hooks"])[..2], ["Stop", "SessionStart"]);
    assert_eq!(
        value["hooks"]["Stop"],
        json!([foreign_group(), group(HookEvent::Stop)])
    );
    assert_eq!(
        value["hooks"]["SessionStart"],
        json!([group(HookEvent::SessionStart)])
    );
    assert_eq!(installed(&value), Installed::All);
}

#[test]
fn uninstall_keeps_foreign_handlers_of_a_shared_group() {
    let settings = json!({ "hooks": { "PreToolUse": [{
        "matcher": "Bash",
        "hooks": [{ "command": "a.sh" }, pult_handler(), { "command": "b.sh" }],
        "extra": 1,
    }] } });
    let value = uninstall(&settings).unwrap();
    let group = &value["hooks"]["PreToolUse"][0];
    assert_eq!(keys(group), ["matcher", "hooks", "extra"]);
    assert_eq!(
        group["hooks"],
        json!([{ "command": "a.sh" }, { "command": "b.sh" }])
    );
}

#[test]
fn uninstall_drops_what_it_emptied() {
    let only_pult = json!([{ "hooks": [pult_handler()] }]);
    let settings = json!({
        "a": 1,
        "hooks": { "Stop": only_pult, "PreCompact": [foreign_group(), { "hooks": [pult_handler()] }] },
        "z": 2,
    });
    let value = uninstall(&settings).unwrap();
    assert_eq!(
        value,
        json!({ "a": 1, "hooks": { "PreCompact": [foreign_group()] }, "z": 2 })
    );
    assert_eq!(keys(&value), ["a", "hooks", "z"]);

    let all_pult = json!({ "a": 1, "hooks": { "Stop": only_pult, "Custom": only_pult }, "z": 2 });
    let value = uninstall(&all_pult).unwrap();
    assert_eq!(value, json!({ "a": 1, "z": 2 }));
    assert_eq!(keys(&value), ["a", "z"]);
}

#[test]
fn uninstall_keeps_what_was_empty_before() {
    for settings in [
        json!({}),
        json!({ "model": "m" }),
        json!({ "hooks": {} }),
        json!({ "hooks": { "Stop": [] } }),
        json!({ "hooks": { "Stop": [{ "hooks": [] }] } }),
    ] {
        assert_eq!(uninstall(&settings).unwrap(), settings);
    }
    let settings =
        json!({ "hooks": { "Stop": [], "SessionEnd": [{ "hooks": [pult_handler()] }] } });
    assert_eq!(
        uninstall(&settings).unwrap(),
        json!({ "hooks": { "Stop": [] } })
    );
}

#[test]
fn odd_groups_and_handlers_are_left_alone() {
    let odd = json!([
        "a string",
        { "matcher": "m" },
        { "hooks": "not an array" },
        { "hooks": ["a string handler", { "command": 7 }, { "command": "~/.pult/bin/pult hook --x" }, pult_handler()] },
    ]);
    let value = uninstall(&json!({ "hooks": { "Stop": odd } })).unwrap();
    let mut expected = odd.clone();
    expected[3]["hooks"].as_array_mut().unwrap().pop();
    assert_eq!(value["hooks"]["Stop"], expected);
}

#[test]
fn shapes_pult_refuses_to_edit() {
    let cases = [
        (json!([1]), EditError::RootNotObject),
        (json!("text"), EditError::RootNotObject),
        (json!({ "hooks": [] }), EditError::HooksNotObject),
        (
            json!({ "hooks": { "Stop": [], "Notification": {} } }),
            EditError::EventNotArray("Notification".into()),
        ),
    ];
    for (settings, err) in cases {
        assert_eq!(install(&settings), Err(err.clone()));
        assert_eq!(uninstall(&settings), Err(err));
    }
}

#[test]
fn edit_errors_explain_themselves() {
    assert_eq!(
        EditError::RootNotObject.to_string(),
        "the settings are not a JSON object"
    );
    assert_eq!(
        EditError::HooksNotObject.to_string(),
        "\"hooks\" in the settings is not an object"
    );
    let err: Box<dyn std::error::Error> = Box::new(EditError::EventNotArray("Stop".into()));
    assert_eq!(
        err.to_string(),
        "hook event \"Stop\" in the settings is not an array"
    );
}

#[test]
fn installed_tells_all_partial_and_none() {
    let (_, original) = foreign();
    assert_eq!(installed(&original), Installed::None);
    assert_eq!(installed(&json!({})), Installed::None);
    assert_eq!(installed(&json!([1])), Installed::None);
    assert_eq!(installed(&json!({ "hooks": "x" })), Installed::None);

    let mut value = install(&original).unwrap();
    assert_eq!(installed(&value), Installed::All);

    value["hooks"]["Stop"] = json!([{ "hooks": [{ "command": HOOK_COMMAND, "timeout": 30 }] }]);
    value["hooks"]["SessionStart"] = json!([{ "hooks": [pult_handler()] }]);
    value["hooks"]["SessionEnd"] = json!({});
    assert_eq!(
        installed(&value),
        Installed::Partial {
            missing: vec!["SessionStart", "Stop", "SessionEnd"]
        }
    );
}
