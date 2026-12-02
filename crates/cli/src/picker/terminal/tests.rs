//! The terminal screen over a stand-in `stty`: the size, the calls in order, the escape
//! sequences around the picker, one restore however the picker ends, and no terminal.

use std::io::{self, Read};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::Path;

use super::*;
use crate::picker::render::HEADER;
use crate::test_support::{Broken, FakeStty};

fn items() -> Vec<Item> {
    vec![Item::NewHere]
}

/// Runs the picker with `keys` on a terminal driven by `stty`: the result and the output.
fn run_on(stty: &FakeStty, keys: &mut dyn Read) -> (io::Result<Option<Item>>, String) {
    let mut out = Vec::new();
    let program = stty.program();
    let mut screen = Terminal {
        stty: &program,
        input: keys,
        out: &mut out,
    };
    let picked = screen.pick(items(), 0);
    (picked, String::from_utf8(out).unwrap())
}

/// The output is one picker between the enter and leave sequences, each written once.
fn assert_wrapped(out: &str) {
    assert!(out.starts_with(ENTER), "{out:?}");
    assert!(out.ends_with(LEAVE), "{out:?}");
    assert_eq!(
        (out.matches(ENTER).count(), out.matches(LEAVE).count()),
        (1, 1)
    );
}

#[test]
fn the_size_is_rows_then_columns_and_never_zero() {
    assert_eq!(parse_size("30 100\n"), Some((100, 30)));
    assert_eq!(parse_size(" 1 1 "), Some((1, 1)));
    for bad in [
        "", "30", "0 100", "30 0", "30 100 5", "a b", "70000 80", "-1 80",
    ] {
        assert_eq!(parse_size(bad), None, "{bad:?}");
    }
}

#[test]
fn a_pick_saves_sizes_raws_draws_and_restores_once() {
    let stty = FakeStty::sized(12, 50);
    let (picked, out) = run_on(&stty, &mut &b"\r"[..]);
    assert_eq!(picked.unwrap(), Some(Item::NewHere));
    assert_eq!(stty.calls(), FakeStty::full_run());
    assert_wrapped(&out);
    assert_eq!(out.matches(HEADER).count(), 1);
    // One frame of 12 rows.
    assert_eq!(out.matches("\r\n").count(), 11);
}

#[test]
fn an_unreadable_size_draws_at_the_fixed_size() {
    let stty = FakeStty::without_size();
    let (picked, out) = run_on(&stty, &mut &b"\r"[..]);
    assert_eq!(picked.unwrap(), Some(Item::NewHere));
    assert_eq!(stty.calls(), FakeStty::full_run());
    assert_eq!(out.matches("\r\n").count(), usize::from(FIXED_SIZE.1) - 1);
}

#[test]
fn a_cancel_restores_once() {
    let stty = FakeStty::sized(12, 50);
    let (picked, out) = run_on(&stty, &mut &b"\x1b"[..]);
    assert_eq!(picked.unwrap(), None);
    assert_eq!(stty.calls(), FakeStty::full_run());
    assert_wrapped(&out);
}

#[test]
fn an_error_from_the_loop_restores_once() {
    let stty = FakeStty::sized(12, 50);
    let (picked, out) = run_on(&stty, &mut Broken);
    assert_eq!(picked.unwrap_err().kind(), io::ErrorKind::BrokenPipe);
    assert_eq!(stty.calls(), FakeStty::full_run());
    assert_wrapped(&out);
}

#[test]
fn a_screen_that_cannot_be_written_still_restores() {
    let stty = FakeStty::sized(12, 50);
    let program = stty.program();
    let mut screen = Terminal {
        stty: &program,
        input: &mut &b"\r"[..],
        out: &mut Broken,
    };
    let picked = screen.pick(items(), 0);
    assert_eq!(picked.unwrap_err().kind(), io::ErrorKind::BrokenPipe);
    assert_eq!(stty.calls(), FakeStty::full_run());
}

#[test]
fn a_terminal_that_refuses_raw_input_is_restored_without_a_picker() {
    let stty = FakeStty::without_raw();
    let (picked, out) = run_on(&stty, &mut &b"\r"[..]);
    assert!(picked.unwrap_err().to_string().contains("raw input"));
    assert_eq!(stty.calls(), FakeStty::full_run());
    assert_eq!(out, LEAVE);
}

/// A key source that panics, like a bug in the loop.
struct Panics;

impl Read for Panics {
    fn read(&mut self, _: &mut [u8]) -> io::Result<usize> {
        panic!("a bug while reading keys");
    }
}

#[test]
fn a_panic_restores_once() {
    let stty = FakeStty::sized(12, 50);
    let mut out = Vec::new();
    let program = stty.program();
    let unwound = catch_unwind(AssertUnwindSafe(|| {
        let mut screen = Terminal {
            stty: &program,
            input: &mut Panics,
            out: &mut out,
        };
        screen.pick(items(), 0)
    }));
    assert!(unwound.is_err());
    assert_eq!(stty.calls(), FakeStty::full_run());
    assert_wrapped(&String::from_utf8(out).unwrap());
}

#[test]
fn without_a_terminal_nothing_is_changed_or_written() {
    let stty = FakeStty::not_a_terminal();
    let (picked, out) = run_on(&stty, &mut &b"\r"[..]);
    assert_eq!(picked.unwrap_err().to_string(), NOT_A_TERMINAL);
    assert_eq!(stty.calls(), ["C|-g"]);
    assert_eq!(out, "");
}

#[test]
fn a_missing_stty_is_an_error_and_writes_nothing() {
    let mut out = Vec::new();
    let mut screen = Terminal {
        stty: Path::new("/nonexistent/stty"),
        input: &mut &b"\r"[..],
        out: &mut out,
    };
    let picked = screen.pick(items(), 0);
    assert_eq!(picked.unwrap_err().kind(), io::ErrorKind::NotFound);
    assert!(out.is_empty());
}
