mod detail;
mod input;
mod record;
mod reduce;
mod seen;
mod store;

use super::HookInput;
use crate::testing::fixture;

/// The session id every hook fixture uses.
const SESSION: &str = "00000000-0000-4000-8000-00000000c0de";

/// The raw text of `crates/core/tests/fixtures/hooks/<name>.json`.
fn raw(name: &str) -> String {
    std::fs::read_to_string(fixture(&format!("hooks/{name}.json"))).expect("fixture present")
}

/// The fixture `name`, parsed; panics when it does not parse.
fn load(name: &str) -> HookInput {
    HookInput::parse(&raw(name)).unwrap_or_else(|| panic!("fixture {name} parses"))
}
