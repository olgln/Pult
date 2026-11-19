mod edit;
mod file;
mod render;

use serde_json::Value;

use crate::testing::fixture;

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
