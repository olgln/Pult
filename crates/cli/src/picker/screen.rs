//! The seam between the picker and the terminal. `pult pick` asks a [`Screen`] to run the
//! picker; [`Streams`] runs it over the given input and output at a fixed size (tests, which
//! have no terminal), and [`super::terminal::Terminal`] on the real terminal (raw mode, its
//! size, the alternate screen, restored afterwards).

use std::io::{self, Read, Write};

use super::items::Item;
use super::run::pick;

/// The size [`Streams`] draws at, (columns, rows); also the terminal's when it cannot be read.
pub const FIXED_SIZE: (u16, u16) = (80, 24);

/// Where the picker is shown and its keys come from.
pub trait Screen {
    /// Runs the picker over `items` (ages at `now_ms`); the chosen item, `None` on cancel.
    fn pick(&mut self, items: Vec<Item>, now_ms: u64) -> io::Result<Option<Item>>;
}

/// The picker over plain streams, drawn at `size` (columns, rows).
pub struct Streams<'a> {
    pub input: &'a mut dyn Read,
    pub out: &'a mut dyn Write,
    pub size: (u16, u16),
}

impl Screen for Streams<'_> {
    fn pick(&mut self, items: Vec<Item>, now_ms: u64) -> io::Result<Option<Item>> {
        pick(items, now_ms, self.input, self.out, self.size)
    }
}
