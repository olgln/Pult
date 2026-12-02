mod edit;
mod file;
mod render;

use std::path::Path;

use serde_json::Value;

use super::{HOOK_COMMAND, handler_path, settings_path};
use crate::testing::fixture;

#[test]
fn the_hook_command_runs_the_handler_in_the_home_folder() {
    let home = Path::new("/home/dev");
    let handler = handler_path(home);
    let in_home = handler.strip_prefix(home).unwrap().to_str().unwrap();
    assert_eq!(HOOK_COMMAND, format!("~/{in_home} hook"));
    assert_eq!(
        settings_path(home),
        Path::new("/home/dev/.claude/settings.json")
    );
}

/// The text of the synthetic settings fixture with foreign hooks, and its parsed value.
fn foreign() -> (String, Value) {
    let text = std::fs::read_to_string(fixture("settings/with_foreign_hooks.json"))
        .expect("read the settings fixture");
    let value = serde_json::from_str(&text).expect("the fixture is valid JSON");
    (text, value)
}

/// The keys of an object, in order.
fn keys(value: &Value) -> Vec<&str> {
    value
        .as_object()
        .expect("an object")
        .keys()
        .map(String::as_str)
        .collect()
}
