//! The loop over a scripted input: one frame per chunk, picks, cancels, the end of input,
//! interrupted reads and failing streams.

use std::io::{self, Read};

use pult_core::sessions::Status;

use super::*;
use crate::picker::render::HEADER;
use crate::picker::screen::{FIXED_SIZE, Screen, Streams};
use crate::test_support::Broken;

fn items() -> Vec<Item> {
    let session = |title: &str| Item::Session {
        id: title.to_string(),
        status: Status::Idle,
        place: None,
        project: "proj".to_string(),
        title: title.to_string(),
        since: 0,
        here: false,
    };
    vec![Item::NewHere, session("alpha"), session("beta")]
}

/// Hands out one scripted chunk per read, then the end of input.
struct Chunks(Vec<io::Result<&'static [u8]>>);

impl Read for Chunks {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        if self.0.is_empty() {
            return Ok(0);
        }
        let chunk = self.0.remove(0)?;
        buf[..chunk.len()].copy_from_slice(chunk);
        Ok(chunk.len())
    }
}

fn run(chunks: Vec<io::Result<&'static [u8]>>) -> (Option<Item>, String) {
    let mut out = Vec::new();
    let picked = pick(items(), 0, &mut Chunks(chunks), &mut out, (40, 10)).unwrap();
    (picked, String::from_utf8(out).unwrap())
}

#[test]
fn down_and_enter_pick_the_second_row() {
    let (picked, out) = run(vec![Ok(b"\x1b[B"), Ok(b"\r")]);
    assert_eq!(picked, Some(items()[1].clone()));
    // One frame before each read.
    assert_eq!(out.matches(HEADER).count(), 2);
}

#[test]
fn keys_in_one_chunk_apply_in_order() {
    let (picked, out) = run(vec![Ok(b"bet\r")]);
    assert_eq!(picked, Some(items()[2].clone()));
    assert_eq!(out.matches(HEADER).count(), 1);
    let (picked, _) = run(vec![Ok(b"\r")]);
    assert_eq!(picked, Some(Item::NewHere));
}

#[test]
fn escape_ctrl_c_and_the_end_of_input_cancel() {
    assert_eq!(run(vec![Ok(b"\x1b")]).0, None);
    assert_eq!(run(vec![Ok(b"x"), Ok(b"\x03")]).0, None);
    assert_eq!(run(vec![Ok(b"\x1b[B")]).0, None);
    let (picked, out) = run(vec![]);
    assert_eq!(picked, None);
    assert_eq!(out.matches(HEADER).count(), 1);
}

#[test]
fn an_interrupted_read_is_retried() {
    let interrupted = Err(io::Error::from(io::ErrorKind::Interrupted));
    let (picked, _) = run(vec![interrupted, Ok(b"\x0e\r")]);
    assert_eq!(picked, Some(items()[1].clone()));
}

#[test]
fn failing_streams_are_errors() {
    let mut out = Vec::new();
    let read = pick(items(), 0, &mut Broken, &mut out, (40, 10));
    assert_eq!(read.unwrap_err().kind(), io::ErrorKind::BrokenPipe);
    let write = pick(items(), 0, &mut io::empty(), &mut Broken, (40, 10));
    assert_eq!(write.unwrap_err().kind(), io::ErrorKind::BrokenPipe);
}

#[test]
fn streams_draw_at_their_size() {
    let mut out = Vec::new();
    let mut screen = Streams {
        input: &mut &b"\x1b[B\r"[..],
        out: &mut out,
        size: FIXED_SIZE,
    };
    assert_eq!(screen.pick(items(), 0).unwrap(), Some(items()[1].clone()));
    let text = String::from_utf8(out).unwrap();
    assert_eq!(text.matches("\r\n").count(), usize::from(FIXED_SIZE.1) - 1);
}
