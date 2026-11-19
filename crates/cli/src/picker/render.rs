//! One frame of the picker as ANSI text for a raw terminal: clear and home, a header (with
//! the filter when there is one), the visible rows, blank lines, a footer hint at the bottom.
//! Lines end in `\r\n` (none after the last, so the screen never scrolls) and are cut to the
//! width by characters, never wrapped. Only basic SGR: bold, dim, underline, reverse and the
//! eight colours.
//!
//! A row: a marker and reverse video for the selection, status, place, project, the title
//! cut so that the age still fits. The last row of a group is underlined, a thin line
//! between "New session here", this folder and the other folders.

use pult_core::sessions::Status;

use super::items::Item;
use super::state::State;
use crate::output::{age, cut, place_tag, status_name};

pub const HEADER: &str = "pult — pick a session";
pub const FOOTER: &str = "↑↓ move · Enter open · type to filter · Esc quit";
pub const NEW_HERE: &str = "+ New session here";
pub const NO_MATCH: &str = "No session matches.";

const CLEAR: &str = "\x1b[H\x1b[2J";

/// How many list rows a frame of `height` lines has: all but the header and the footer.
pub fn list_rows(height: usize) -> usize {
    height.saturating_sub(2).max(1)
}

/// The frame for `state` on a `width` × `height` screen at `now_ms`.
pub fn frame(state: &State, now_ms: u64, width: usize, height: usize) -> String {
    let mut header = Line::new(width);
    header.put(HEADER, "\x1b[1m", "\x1b[22m");
    if !state.filter().is_empty() {
        header.put(&format!("  filter: {}", state.filter()), "", "");
    }
    let mut lines = vec![header.text];
    let visible = state.visible();
    for position in visible.clone() {
        lines.push(row(state, position, now_ms, width));
    }
    if state.matches().is_empty() {
        let mut none = Line::new(width);
        none.put(&format!("  {NO_MATCH}"), "\x1b[2m", "\x1b[22m");
        lines.push(none.text);
    }
    lines.resize(1 + list_rows(height), String::new());
    let mut footer = Line::new(width);
    footer.put(FOOTER, "\x1b[2m", "\x1b[22m");
    lines.push(footer.text);
    format!("{CLEAR}{}", lines.join("\r\n"))
}

/// The row of the match at `position`.
fn row(state: &State, position: usize, now_ms: u64, width: usize) -> String {
    let items = state.items();
    let item = &items[state.matches()[position]];
    let selected = state.selected() == Some(position);
    let mut line = Line::new(width);
    line.put(if selected { "› " } else { "  " }, "", "");
    match item {
        Item::NewHere => line.put(NEW_HERE, "\x1b[1m", "\x1b[22m"),
        Item::Session {
            status,
            place,
            project,
            title,
            since,
            ..
        } => {
            let (on, off) = colour(*status);
            line.put(&format!("{:<11}", status_name(*status)), on, off);
            line.put(&format!(" {:<10} {project}  ", place_tag(*place)), "", "");
            let age = format!("  {}", age(*since, now_ms));
            let room = line.left.saturating_sub(age.chars().count());
            if room > 0 {
                line.put(&cut(title, room), "", "");
            }
            line.put(&age, "", "");
        }
    }
    line.pad();
    let next = state.matches().get(position + 1).map(|&i| items[i].group());
    let ends_group = next.is_some_and(|group| group != item.group());
    let mut text = line.text;
    if ends_group {
        text = format!("\x1b[4m{text}\x1b[24m");
    }
    if selected {
        text = format!("\x1b[7m{text}\x1b[27m");
    }
    text
}

/// The SGR codes around a status word.
fn colour(status: Status) -> (&'static str, &'static str) {
    match status {
        Status::NeedsYou => ("\x1b[33m", "\x1b[39m"),
        Status::Error => ("\x1b[31m", "\x1b[39m"),
        Status::Done => ("\x1b[32m", "\x1b[39m"),
        Status::Working => ("\x1b[36m", "\x1b[39m"),
        Status::Idle => ("", ""),
        Status::NotRunning => ("\x1b[2m", "\x1b[22m"),
    }
}

/// A line being built, never longer than its width in characters.
struct Line {
    text: String,
    /// Characters still free.
    left: usize,
}

impl Line {
    fn new(width: usize) -> Self {
        Line {
            text: String::new(),
            left: width,
        }
    }

    /// Adds `piece` between the SGR codes `on` and `off`, cut with `…` when it does not fit.
    fn put(&mut self, piece: &str, on: &str, off: &str) {
        if self.left == 0 {
            return;
        }
        let shown = cut(piece, self.left);
        self.left -= shown.chars().count();
        self.text.push_str(&format!("{on}{shown}{off}"));
    }

    /// Fills the rest with spaces, so reverse video and the underline span the whole width.
    fn pad(&mut self) {
        self.text.push_str(&" ".repeat(self.left));
        self.left = 0;
    }
}

#[cfg(test)]
mod tests;
