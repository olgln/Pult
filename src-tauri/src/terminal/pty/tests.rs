//! Tests of the PTY, one file per module: `session` runs plain commands in a real PTY,
//! `reader` and `writer` drive the threads' loops directly, `size` and `error` are pure.
//! This file holds the values they share.

use super::{Spawn, TermSize};
use crate::test_support::words;

mod error;
mod reader;
mod session;
mod size;
mod writer;

/// What runs `words` with the app's environment, in the app's folder.
fn spec(list: &[&str]) -> Spawn {
    Spawn {
        argv: words(list),
        ..Spawn::default()
    }
}

/// A size that must be valid.
fn size(cols: u16, rows: u16) -> TermSize {
    TermSize::new(cols, rows).unwrap()
}
