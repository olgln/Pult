//! Lenient parsing of one history line: only JSON objects are records, and only the
//! top-level fields the session list needs are taken. A field of an unexpected type reads as
//! absent; large fields (`message`, `toolUseResult`) are skipped without being built.

use serde::Deserialize;
use serde::de::{Deserializer, IgnoredAny};
use serde_json::Value;

/// The top-level fields of a record.
#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub(super) struct Head {
    #[serde(rename = "type", deserialize_with = "text")]
    pub(super) kind: Option<String>,
    #[serde(deserialize_with = "text")]
    pub(super) timestamp: Option<String>,
    #[serde(deserialize_with = "text")]
    pub(super) cwd: Option<String>,
    #[serde(deserialize_with = "text")]
    pub(super) git_branch: Option<String>,
    #[serde(deserialize_with = "text")]
    pub(super) custom_title: Option<String>,
    #[serde(deserialize_with = "text")]
    pub(super) ai_title: Option<String>,
    #[serde(deserialize_with = "text")]
    pub(super) relocated_cwd: Option<String>,
    #[serde(deserialize_with = "text")]
    pub(super) continued_in_session_id: Option<String>,
    #[serde(deserialize_with = "flag")]
    pub(super) is_meta: bool,
    #[serde(deserialize_with = "flag")]
    pub(super) is_sidechain: bool,
    pub(super) tool_use_result: Option<IgnoredAny>,
    #[serde(rename = "sourceToolUseID")]
    pub(super) source_tool_use_id: Option<IgnoredAny>,
    pub(super) origin: Option<Value>,
}

/// The record on one line; `None` for a line that is not a JSON object.
pub(super) fn parse_head(line: &[u8]) -> Option<Head> {
    // A struct also deserializes from a JSON array; only objects are records.
    if line.iter().find(|b| !b.is_ascii_whitespace()) != Some(&b'{') {
        return None;
    }
    serde_json::from_slice(line).ok()
}

/// A non-empty string, trimmed; any other value (or an empty string) becomes `None`.
fn text<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Option<String>, D::Error> {
    Ok(match Value::deserialize(deserializer)? {
        Value::String(s) if !s.trim().is_empty() => Some(s.trim().to_string()),
        _ => None,
    })
}

/// `true` only for a JSON `true`.
fn flag<'de, D: Deserializer<'de>>(deserializer: D) -> Result<bool, D::Error> {
    Ok(matches!(
        Value::deserialize(deserializer)?,
        Value::Bool(true)
    ))
}
