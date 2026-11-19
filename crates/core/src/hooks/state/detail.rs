//! The short text shown beside a tool's name, e.g. the command or the file being edited.
//!
//! Only one argument per known tool is used, chosen to say what is going on while carrying
//! as little as possible: never file contents (`content`, `new_string`, ...), prompts or
//! query strings of URLs.

use serde_json::Value;

/// The longest detail, in characters.
const MAX_DETAIL_CHARS: usize = 60;

/// A short description of a tool call, or `None` for an unknown tool or a missing or empty
/// argument. Whitespace runs collapse to one space; longer texts are cut to 60 characters
/// and end with `…`.
pub fn detail(tool_name: &str, tool_input: Option<&Value>) -> Option<String> {
    let field = match tool_name {
        "Bash" => "command",
        "Read" | "Edit" | "Write" | "MultiEdit" => "file_path",
        "NotebookEdit" => "notebook_path",
        "Grep" | "Glob" => "pattern",
        "WebFetch" => "url",
        "WebSearch" => "query",
        "Agent" | "Task" => "description",
        _ => return None,
    };
    let raw = tool_input?.get(field)?.as_str()?;
    let raw = match tool_name {
        "WebFetch" => raw.split(['?', '#']).next().unwrap_or(raw),
        _ => raw,
    };
    clip(raw, MAX_DETAIL_CHARS)
}

/// `text` with whitespace runs collapsed to one space and trimmed, cut to `max_chars`
/// characters (not bytes) with a trailing `…` when cut; `None` when nothing is left.
pub(super) fn clip(text: &str, max_chars: usize) -> Option<String> {
    let collapsed = text.split_whitespace().collect::<Vec<_>>().join(" ");
    if collapsed.is_empty() {
        return None;
    }
    match collapsed.char_indices().nth(max_chars) {
        None => Some(collapsed),
        Some((cut, _)) => Some(format!("{}…", collapsed[..cut].trim_end())),
    }
}
