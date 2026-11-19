//! Pure edits of parsed settings: add Pult's hook entries, remove them, and tell whether
//! they are there. Everything Pult does not own keeps its value and its key order.

use std::fmt;

use serde_json::{Map, Value, json};

/// The command every Pult hook entry runs.
pub const HOOK_COMMAND: &str = "~/.pult/bin/pult hook";

/// The hook events Pult registers for, in the order new event keys are added.
pub const EVENTS: [&str; 12] = [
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
];

/// The timeout of every Pult hook entry, in seconds.
pub const TIMEOUT_SECS: u64 = 5;

/// The one event whose Pult entry runs synchronously (no `"async": true`).
const SYNC_EVENT: &str = "SessionStart";

/// Whether Pult's current entries are in the settings.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Installed {
    /// Every event in [`EVENTS`] has Pult's current entry.
    All,
    /// Some events lack it (or have an outdated one); listed in [`EVENTS`] order.
    Partial { missing: Vec<&'static str> },
    /// No event has it.
    None,
}

/// Settings Pult refuses to edit, because their shape is not what Claude Code reads.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EditError {
    /// The file's top level is not a JSON object.
    RootNotObject,
    /// The `hooks` key is not a JSON object.
    HooksNotObject,
    /// The value of this event under `hooks` is not an array.
    EventNotArray(String),
}

impl fmt::Display for EditError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            EditError::RootNotObject => write!(f, "the settings are not a JSON object"),
            EditError::HooksNotObject => write!(f, "\"hooks\" in the settings is not an object"),
            EditError::EventNotArray(event) => {
                write!(f, "hook event \"{event}\" in the settings is not an array")
            }
        }
    }
}

impl std::error::Error for EditError {}

/// Pult's group for `event`: one command handler, no `matcher`.
pub fn group(event: &str) -> Value {
    json!({ "hooks": [handler(event)] })
}

fn handler(event: &str) -> Value {
    let mut handler =
        json!({ "type": "command", "command": HOOK_COMMAND, "timeout": TIMEOUT_SECS });
    if event != SYNC_EVENT {
        handler["async"] = Value::Bool(true);
    }
    handler
}

/// The settings with Pult's group appended to the end of every event in [`EVENTS`]. Old Pult
/// entries are removed first, so installing twice gives the same value and an outdated entry
/// is replaced. Missing `hooks` and event keys are added after the existing ones.
pub fn install(settings: &Value) -> Result<Value, EditError> {
    let mut root = strip(settings, false)?;
    let mut hooks = match root.get("hooks") {
        Some(Value::Object(hooks)) => hooks.clone(),
        _ => Map::new(),
    };
    for event in EVENTS {
        match hooks.get_mut(event) {
            Some(Value::Array(groups)) => groups.push(group(event)),
            _ => {
                hooks.insert(event.to_string(), json!([group(event)]));
            }
        }
    }
    root.insert("hooks".to_string(), Value::Object(hooks));
    Ok(Value::Object(root))
}

/// The settings without any handler whose `command` is [`HOOK_COMMAND`], in any event. A
/// group, event or `hooks` object left empty by that removal is dropped too; anything that
/// was empty before stays.
pub fn uninstall(settings: &Value) -> Result<Value, EditError> {
    strip(settings, true).map(Value::Object)
}

/// Whether every event in [`EVENTS`] has Pult's current handler, exactly as [`group`] makes
/// it. Settings of the wrong shape read as [`Installed::None`].
pub fn installed(settings: &Value) -> Installed {
    let hooks = settings.get("hooks");
    let missing: Vec<&'static str> = EVENTS
        .into_iter()
        .filter(|event| !has_current(hooks.and_then(|h| h.get(event)), event))
        .collect();
    match missing.len() {
        0 => Installed::All,
        n if n == EVENTS.len() => Installed::None,
        _ => Installed::Partial { missing },
    }
}

fn has_current(groups: Option<&Value>, event: &str) -> bool {
    let wanted = handler(event);
    groups.and_then(Value::as_array).is_some_and(|groups| {
        groups.iter().any(|group| {
            group
                .get("hooks")
                .and_then(Value::as_array)
                .is_some_and(|handlers| handlers.contains(&wanted))
        })
    })
}

/// The root object without Pult's handlers. With `prune`, an event or `hooks` emptied by the
/// removal is dropped; without it, both stay (empty) so [`install`] refills them in place.
fn strip(settings: &Value, prune: bool) -> Result<Map<String, Value>, EditError> {
    let root = settings.as_object().ok_or(EditError::RootNotObject)?;
    let Some(hooks) = root.get("hooks") else {
        return Ok(root.clone());
    };
    let hooks = hooks.as_object().ok_or(EditError::HooksNotObject)?;
    let mut kept = Map::new();
    let mut removed = false;
    for (event, groups) in hooks {
        let groups = groups
            .as_array()
            .ok_or_else(|| EditError::EventNotArray(event.clone()))?;
        match strip_groups(groups) {
            None => {
                kept.insert(event.clone(), Value::Array(groups.clone()));
            }
            Some(left) => {
                removed = true;
                if !(prune && left.is_empty()) {
                    kept.insert(event.clone(), Value::Array(left));
                }
            }
        }
    }
    let drop_hooks = prune && removed && kept.is_empty();
    let mut kept = Some(kept);
    Ok(root
        .iter()
        .filter(|(key, _)| !(drop_hooks && *key == "hooks"))
        .map(|(key, value)| match key.as_str() {
            "hooks" => (key.clone(), Value::Object(kept.take().unwrap_or_default())),
            _ => (key.clone(), value.clone()),
        })
        .collect())
}

/// What removing Pult's handlers did to one group.
enum Stripped {
    /// No Pult handler in it (or it is not a group): keep it as it is.
    Untouched,
    /// Only Pult handlers in it: drop it.
    Emptied,
    /// Some Pult handlers removed; this is what is left.
    Kept(Value),
}

/// The groups left after removing Pult's handlers; `None` when nothing was removed.
fn strip_groups(groups: &[Value]) -> Option<Vec<Value>> {
    let mut removed = false;
    let mut left = Vec::with_capacity(groups.len());
    for group in groups {
        match strip_group(group) {
            Stripped::Untouched => left.push(group.clone()),
            Stripped::Emptied => removed = true,
            Stripped::Kept(group) => {
                removed = true;
                left.push(group);
            }
        }
    }
    removed.then_some(left)
}

fn strip_group(group: &Value) -> Stripped {
    let Some(handlers) = group.get("hooks").and_then(Value::as_array) else {
        return Stripped::Untouched;
    };
    let left: Vec<Value> = handlers
        .iter()
        .filter(|handler| !is_pult(handler))
        .cloned()
        .collect();
    if left.len() == handlers.len() {
        Stripped::Untouched
    } else if left.is_empty() {
        Stripped::Emptied
    } else {
        let mut group = group.clone();
        group["hooks"] = Value::Array(left);
        Stripped::Kept(group)
    }
}

fn is_pult(handler: &Value) -> bool {
    handler
        .get("command")
        .and_then(Value::as_str)
        .is_some_and(|command| command.trim() == HOOK_COMMAND)
}
