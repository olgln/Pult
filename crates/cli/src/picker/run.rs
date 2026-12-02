//! The picker's loop: draw a frame, read one chunk, decode it, apply each key, until a pick,
//! a cancel or the end of the input (a cancel).

use std::io::{self, ErrorKind, Read, Write};

use super::items::Item;
use super::keys::decode;
use super::render::{frame, list_rows};
use super::state::{State, Step};

/// The most bytes read at once; a key or an escape sequence is far shorter.
const CHUNK: usize = 64;

/// Shows `items` on `out`, a screen of `size` (columns, rows), with ages at `now_ms`, and
/// reads keys from `input`. The chosen item, or `None` when the user cancelled or the input
/// ended. Fails only when `input` or `out` does.
pub fn pick(
    items: Vec<Item>,
    now_ms: u64,
    input: &mut dyn Read,
    out: &mut dyn Write,
    size: (u16, u16),
) -> io::Result<Option<Item>> {
    let (width, height) = (usize::from(size.0), usize::from(size.1));
    let mut state = State::new(items, list_rows(height));
    let mut buf = [0u8; CHUNK];
    loop {
        out.write_all(frame(&state, now_ms, width, height).as_bytes())?;
        out.flush()?;
        let read = match input.read(&mut buf) {
            Ok(0) => return Ok(None),
            Ok(read) => read,
            Err(e) if e.kind() == ErrorKind::Interrupted => continue,
            Err(e) => return Err(e),
        };
        for key in decode(&buf[..read]) {
            match state.apply(key) {
                Step::Continue => {}
                Step::Pick(index) => return Ok(Some(state.items()[index].clone())),
                Step::Cancel => return Ok(None),
            }
        }
    }
}

#[cfg(test)]
mod tests;
