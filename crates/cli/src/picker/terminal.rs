//! The picker on the real terminal, a [`Screen`] driven by `stty` (no terminal library, no
//! `unsafe`): save the settings (`stty -g`), read the size (`stty size`), switch to raw
//! input without echo (`stty raw -echo`), enter the alternate screen and hide the cursor;
//! then the usual loop ([`pick`]) over the given input and output. Afterwards, whatever
//! happened (a pick, a cancel, an error, a panic), a [`Restore`] guard shows the cursor,
//! leaves the alternate screen and restores the saved settings, once, when it is dropped.
//!
//! `stty` acts on its standard input, so every call inherits ours; its output is captured,
//! and `LC_ALL=C` keeps it plain. When `stty -g` fails, standard input is not a terminal:
//! the error says [`NOT_A_TERMINAL`] and nothing is written to the screen.

use std::io::{self, Read, Write};
use std::path::Path;
use std::process::{Command, Stdio};

use super::items::Item;
use super::run::pick;
use super::screen::{FIXED_SIZE, Screen};

/// The `stty` program `pult` uses.
pub const STTY: &str = "/bin/stty";

/// The error message when standard input is not a terminal.
pub const NOT_A_TERMINAL: &str = "not a terminal";

/// Enter the alternate screen, hide the cursor.
pub const ENTER: &str = "\x1b[?1049h\x1b[?25l";

/// Show the cursor, leave the alternate screen.
pub const LEAVE: &str = "\x1b[?25h\x1b[?1049l";

/// The picker on the terminal behind `input` and `out`, driven by the `stty` program.
pub struct Terminal<'a> {
    pub stty: &'a Path,
    pub input: &'a mut dyn Read,
    pub out: &'a mut dyn Write,
}

impl Screen for Terminal<'_> {
    fn pick(&mut self, items: Vec<Item>, now_ms: u64) -> io::Result<Option<Item>> {
        let saved = match stty(self.stty, &["-g"])? {
            Some(saved) => saved.trim().to_string(),
            None => return Err(io::Error::other(NOT_A_TERMINAL)),
        };
        let size = stty(self.stty, &["size"])
            .ok()
            .flatten()
            .and_then(|text| parse_size(&text))
            .unwrap_or(FIXED_SIZE);
        let guard = Restore {
            stty: self.stty,
            saved,
            out: &mut *self.out,
        };
        if stty(guard.stty, &["raw", "-echo"])?.is_none() {
            return Err(io::Error::other("cannot switch the terminal to raw input"));
        }
        guard.out.write_all(ENTER.as_bytes())?;
        pick(items, now_ms, self.input, &mut *guard.out, size)
    }
}

/// Undoes the terminal changes when dropped.
struct Restore<'a> {
    stty: &'a Path,
    /// The settings `stty -g` printed.
    saved: String,
    out: &'a mut dyn Write,
}

impl Drop for Restore<'_> {
    fn drop(&mut self) {
        // Best effort: there is nothing better to do if the terminal is gone.
        let _ = self.out.write_all(LEAVE.as_bytes());
        let _ = self.out.flush();
        let _ = stty(self.stty, &[&self.saved]);
    }
}

/// Runs `stty args` on our standard input: its output when it succeeded, `None` when it
/// ran and failed, an error when it could not run.
fn stty(program: &Path, args: &[&str]) -> io::Result<Option<String>> {
    let output = Command::new(program)
        .args(args)
        .env("LC_ALL", "C")
        .stdin(Stdio::inherit())
        .output()?;
    Ok(output
        .status
        .success()
        .then(|| String::from_utf8_lossy(&output.stdout).into_owned()))
}

/// The (columns, rows) in what `stty size` prints ("rows columns"); `None` unless it is
/// exactly two numbers above 0.
pub fn parse_size(text: &str) -> Option<(u16, u16)> {
    let mut words = text.split_whitespace();
    let rows: u16 = words.next()?.parse().ok()?;
    let cols: u16 = words.next()?.parse().ok()?;
    (words.next().is_none() && rows > 0 && cols > 0).then_some((cols, rows))
}

#[cfg(test)]
mod tests;
