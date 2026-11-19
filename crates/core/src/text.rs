//! Putting text on one short line: collapsing runs of whitespace and cutting to a length.
//! Lengths are counted in characters, never bytes, so a cut never splits a character.

/// The words of `text` (split at whitespace) joined by single spaces; trimmed.
pub(crate) fn collapse(text: &str) -> String {
    collapse_by(text, char::is_whitespace)
}

/// `text` on one line with runs of whitespace collapsed ([`collapse`]); `None` when nothing
/// is left.
pub(crate) fn one_line(text: &str) -> Option<String> {
    let line = collapse(text);
    (!line.is_empty()).then_some(line)
}

/// The pieces of `text` between characters for which `is_gap` says yes, empty ones
/// dropped, joined by single spaces.
pub(crate) fn collapse_by(text: &str, is_gap: impl Fn(char) -> bool) -> String {
    text.split(is_gap)
        .filter(|word| !word.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
}

/// The first `max_chars` characters of `text`, with trailing whitespace trimmed when it
/// was cut; `text` itself when it is not longer.
pub(crate) fn cut(text: &str, max_chars: usize) -> &str {
    cut_off(text, max_chars).unwrap_or(text)
}

/// Like [`cut`], but a text that was cut ends with `…` (one character more than
/// `max_chars`).
pub(crate) fn cut_with_ellipsis(text: &str, max_chars: usize) -> String {
    match cut_off(text, max_chars) {
        Some(short) => format!("{short}…"),
        None => text.to_string(),
    }
}

/// [`cut`]'s result when `text` is longer than `max_chars` characters; `None` otherwise.
fn cut_off(text: &str, max_chars: usize) -> Option<&str> {
    let (end, _) = text.char_indices().nth(max_chars)?;
    Some(text[..end].trim_end())
}

#[cfg(test)]
mod tests;
