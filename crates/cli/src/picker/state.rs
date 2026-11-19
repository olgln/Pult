//! The picker's model, pure: the items, the filter, the items that match it, the selection
//! and the viewport. [`State::apply`] takes one key and says what happens next ([`Step`]).
//!
//! - The filter is a case-insensitive substring of a session's title or project.
//!   "New session here" matches only the empty filter: typing always searches sessions.
//! - Typing extends the filter, Backspace shortens it; either moves the selection to the
//!   first match. Escape clears a filter, or cancels when there is none; Ctrl-C cancels.
//! - Enter picks the selected match; with no match it does nothing.
//! - The selection never leaves the matches, and the viewport (`rows` lines) always shows it.

use std::ops::Range;

use super::items::Item;
use super::keys::Key;

/// What the picker does after a key.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Step {
    Continue,
    /// Open the item at this index of [`State::items`].
    Pick(usize),
    Cancel,
}

/// Everything the picker shows; see the module doc.
#[derive(Debug, Clone)]
pub struct State {
    items: Vec<Item>,
    filter: String,
    /// Indices into `items`, in order.
    matches: Vec<usize>,
    /// The selection, a position in `matches` (0 when there are none).
    selected: usize,
    /// The first visible position in `matches`.
    top: usize,
    /// How many rows the viewport has, at least 1.
    rows: usize,
}

impl State {
    /// The picker over `items`, nothing filtered, the first item selected, `rows` lines
    /// for the list.
    pub fn new(items: Vec<Item>, rows: usize) -> Self {
        State {
            matches: (0..items.len()).collect(),
            items,
            filter: String::new(),
            selected: 0,
            top: 0,
            rows: rows.max(1),
        }
    }

    pub fn items(&self) -> &[Item] {
        &self.items
    }

    pub fn filter(&self) -> &str {
        &self.filter
    }

    /// The indices into [`State::items`] that match the filter, in order.
    pub fn matches(&self) -> &[usize] {
        &self.matches
    }

    /// The selected position in [`State::matches`]; `None` when nothing matches.
    pub fn selected(&self) -> Option<usize> {
        (!self.matches.is_empty()).then_some(self.selected)
    }

    /// The positions in [`State::matches`] the viewport shows.
    pub fn visible(&self) -> Range<usize> {
        self.top..self.matches.len().min(self.top + self.rows)
    }

    /// Takes one key.
    pub fn apply(&mut self, key: Key) -> Step {
        let last = self.matches.len().saturating_sub(1);
        match key {
            Key::Up => self.select(self.selected.saturating_sub(1)),
            Key::Down => self.select(self.selected + 1),
            Key::PageUp => self.select(self.selected.saturating_sub(self.rows)),
            Key::PageDown => self.select(self.selected + self.rows),
            Key::Home => self.select(0),
            Key::End => self.select(last),
            Key::Enter => {
                return self
                    .matches
                    .get(self.selected)
                    .map_or(Step::Continue, |&i| Step::Pick(i));
            }
            Key::Escape if self.filter.is_empty() => return Step::Cancel,
            Key::Escape => self.set_filter(String::new()),
            Key::CtrlC => return Step::Cancel,
            Key::Backspace => {
                let mut filter = self.filter.clone();
                if filter.pop().is_some() {
                    self.set_filter(filter);
                }
            }
            Key::Char(c) => self.set_filter(format!("{}{c}", self.filter)),
        }
        Step::Continue
    }

    /// Selects `position`, kept inside the matches, and scrolls to it.
    fn select(&mut self, position: usize) {
        self.selected = position.min(self.matches.len().saturating_sub(1));
        self.scroll();
    }

    fn set_filter(&mut self, filter: String) {
        let needle = filter.to_lowercase();
        self.matches = (0..self.items.len())
            .filter(|&i| matches(&self.items[i], &needle))
            .collect();
        self.filter = filter;
        self.top = 0;
        self.select(0);
    }

    /// Moves the viewport the least so that it shows the selection.
    fn scroll(&mut self) {
        if self.selected < self.top {
            self.top = self.selected;
        } else if self.selected >= self.top + self.rows {
            self.top = self.selected + 1 - self.rows;
        }
    }
}

/// Whether `item` matches the lower-case `needle`.
fn matches(item: &Item, needle: &str) -> bool {
    match item {
        Item::NewHere => needle.is_empty(),
        Item::Session { title, project, .. } => {
            title.to_lowercase().contains(needle) || project.to_lowercase().contains(needle)
        }
    }
}

#[cfg(test)]
mod tests;
