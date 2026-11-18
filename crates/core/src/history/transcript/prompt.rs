//! What counts as the first prompt the person typed: which `user` records may hold one, which
//! text inside them Claude Code wrote instead (commands, reminders, interruptions), and how
//! the kept text is put on one short line.

use serde::Deserialize;
use serde_json::Value;

use super::PROMPT_CHARS;
use super::record::Head;

#[derive(Deserialize)]
struct UserLine {
    #[serde(default)]
    message: Value,
}

/// Whether a `user` record may hold text the person typed: not a tool result, not a meta
/// (synthetic) record, not a subagent's record, and not a message from a channel, a peer
/// session or a task notification.
pub(super) fn is_typed_record(head: &Head) -> bool {
    let origin = head
        .origin
        .as_ref()
        .and_then(|origin| origin.get("kind"))
        .and_then(Value::as_str);
    !head.is_meta
        && !head.is_sidechain
        && head.tool_use_result.is_none()
        && head.source_tool_use_id.is_none()
        && origin.is_none_or(|kind| kind == "human")
}

/// The typed text of a `user` record: string content, or the text blocks of block content
/// (images ignored). A record with a tool result block holds none.
pub(super) fn typed_prompt(line: &[u8]) -> Option<String> {
    let record: UserLine = serde_json::from_slice(line).ok()?;
    let parts: Vec<&str> = match record.message.get("content")? {
        Value::String(s) => vec![s.as_str()],
        Value::Array(blocks) => {
            if blocks.iter().any(|b| block_type(b) == Some("tool_result")) {
                return None;
            }
            blocks
                .iter()
                .filter(|b| block_type(b) == Some("text"))
                .filter_map(|b| b.get("text")?.as_str())
                .collect()
        }
        _ => return None,
    };
    let typed: Vec<&str> = parts.into_iter().filter(|s| is_typed(s)).collect();
    if typed.is_empty() {
        return None;
    }
    Some(one_line(&typed.join(" "), PROMPT_CHARS))
}

fn block_type(block: &Value) -> Option<&str> {
    block.get("type")?.as_str()
}

/// Text that Claude Code wrote rather than the person: empty, a tag-wrapped command or
/// reminder (`<command-name>`, `<system-reminder>`, ...), or an interruption marker.
fn is_typed(text: &str) -> bool {
    let text = text.trim_start();
    !text.is_empty() && !text.starts_with('<') && !text.starts_with("[Request interrupted")
}

/// Collapses all whitespace to single spaces and cuts to `max` characters.
pub(super) fn one_line(text: &str, max: usize) -> String {
    // Each word is at least one character, so `max` words are always enough.
    let mut line = text
        .split_whitespace()
        .take(max)
        .collect::<Vec<_>>()
        .join(" ");
    if let Some((end, _)) = line.char_indices().nth(max) {
        line.truncate(end);
        line.truncate(line.trim_end().len());
    }
    line
}
