//! A terminal size in character cells, checked once when it comes in from the UI.

use portable_pty::PtySize;

use super::PtyError;

/// The largest terminal accepted, in either direction.
pub const MAX_CELLS: u16 = 2000;

/// A terminal size in character cells.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TermSize {
    pub(super) cols: u16,
    pub(super) rows: u16,
}

impl TermSize {
    /// Both sides must be between 1 and [`MAX_CELLS`].
    pub fn new(cols: u16, rows: u16) -> Result<Self, PtyError> {
        let ok = |n: u16| (1..=MAX_CELLS).contains(&n);
        if ok(cols) && ok(rows) {
            Ok(TermSize { cols, rows })
        } else {
            Err(PtyError::InvalidSize { cols, rows })
        }
    }

    pub(super) fn pty_size(self) -> PtySize {
        PtySize {
            rows: self.rows,
            cols: self.cols,
            pixel_width: 0,
            pixel_height: 0,
        }
    }
}

/// `<cols>x<rows>`, as in the log.
impl std::fmt::Display for TermSize {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}x{}", self.cols, self.rows)
    }
}
