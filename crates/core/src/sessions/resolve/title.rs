//! A row's title: which source wins, and how its text is cleaned up.

use crate::history::IndexedSession;

/// The title of a session that has none of its own.
pub const UNTITLED: &str = "Untitled session";

/// The first usable title: the user's own from Pult (`labels`), then Claude Code's custom
/// title (`custom-title`), the live process's name (registry), the generated title
/// (`ai-title`), the first prompt.
pub(super) fn title(
    pult: Option<&str>,
    history: Option<&IndexedSession>,
    live_name: Option<&str>,
) -> String {
    let meta = history.map(|h| &h.meta);
    [
        pult,
        meta.and_then(|m| m.custom_title.as_deref()),
        live_name,
        meta.and_then(|m| m.ai_title.as_deref()),
        meta.and_then(|m| m.first_prompt.as_deref()),
    ]
    .into_iter()
    .flatten()
    .find_map(one_line)
    .unwrap_or_else(|| UNTITLED.to_string())
}

/// The text on one line with runs of whitespace collapsed; `None` when nothing is left.
fn one_line(text: &str) -> Option<String> {
    let line = text.split_whitespace().collect::<Vec<_>>().join(" ");
    (!line.is_empty()).then_some(line)
}
