//! A row's title and detail line: which source wins, and how their text is cleaned up.

use crate::history::IndexedSession;
use crate::text;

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
    .find_map(text::one_line)
    .unwrap_or_else(|| UNTITLED.to_string())
}

/// A second line that tells apart rows with the same title (one named conversation continued
/// through `/clear` leaves many files with one `custom-title`): the first of the generated
/// title (`ai-title`) and the first prompt that is not empty and differs from `title`.
pub(super) fn detail(title: &str, history: Option<&IndexedSession>) -> Option<String> {
    let meta = history.map(|h| &h.meta)?;
    [meta.ai_title.as_deref(), meta.first_prompt.as_deref()]
        .into_iter()
        .flatten()
        .filter_map(text::one_line)
        .find(|line| line != title)
}
