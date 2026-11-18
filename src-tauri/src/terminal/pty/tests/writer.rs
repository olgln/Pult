//! The input side: the write loop ends when the PTY refuses input.

use std::fs::File;
use std::sync::mpsc;

use super::super::writer::write_all;

#[test]
fn write_all_stops_when_the_pty_refuses() {
    let (tx, rx) = mpsc::channel();
    tx.send(b"x".to_vec()).unwrap();
    drop(tx);
    // A read-only file refuses writes.
    let file = File::open("/dev/null").unwrap();
    write_all(file, &rx);
}
