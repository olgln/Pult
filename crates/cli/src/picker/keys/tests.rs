//! The decoding table: every key, sequences cut off or unknown, UTF-8 text.

use super::*;
use Key::*;

#[test]
fn the_key_table() {
    let table: &[(&[u8], &[Key])] = &[
        (b"\x1b[A", &[Up]),
        (b"\x1b[B", &[Down]),
        (b"\x1bOA", &[Up]),
        (b"\x1bOB", &[Down]),
        (b"\x1b[1;5A", &[Up]),
        (b"\x1b[5~", &[PageUp]),
        (b"\x1b[6~", &[PageDown]),
        (b"\x1b[H\x1b[1~\x1b[7~\x1bOH", &[Home, Home, Home, Home]),
        (b"\x1b[F\x1b[4~\x1b[8~\x1bOF", &[End, End, End, End]),
        (b"\r", &[Enter]),
        (b"\n", &[Enter]),
        (b"\r\n", &[Enter]),
        (b"\r\r", &[Enter, Enter]),
        (b"\x1b", &[Escape]),
        (b"\x1b\x1b", &[Escape, Escape]),
        (b"\x7f\x08", &[Backspace, Backspace]),
        (b"\x03", &[CtrlC]),
        (b"\x0e\x10", &[Down, Up]),
        (b"ab Z", &[Char('a'), Char('b'), Char(' '), Char('Z')]),
    ];
    for (bytes, keys) in table {
        assert_eq!(decode(bytes), *keys, "{bytes:?}");
    }
}

#[test]
fn utf8_text_including_cyrillic() {
    let text = "Привет é 中🙂";
    let keys: Vec<Key> = text.chars().map(Char).collect();
    assert_eq!(decode(text.as_bytes()), keys);
}

#[test]
fn unknown_or_cut_off_sequences_are_ignored() {
    let table: &[(&[u8], &[Key])] = &[
        // Unknown CSI and SS3 finals, then a real key.
        (b"\x1b[Zx", &[Char('x')]),
        (b"\x1b[2~x", &[Char('x')]),
        (b"\x1bOPx", &[Char('x')]),
        // Cut off at the end of the chunk.
        (b"x\x1b[", &[Char('x')]),
        (b"x\x1b[1;5", &[Char('x')]),
        (b"x\x1bO", &[Char('x')]),
        // Broken by another sequence.
        (b"\x1b[\x1b[A", &[Up]),
        // Alt+key, also with a Cyrillic character.
        (b"\x1bxy", &[Char('y')]),
        ("\x1bжy".as_bytes(), &[Char('y')]),
        // Other control bytes, C1 controls, bytes that are not UTF-8.
        (b"\x00\x01\x09y", &[Char('y')]),
        ("\u{85}y".as_bytes(), &[Char('y')]),
        (b"\xff\x80\xc0y", &[Char('y')]),
        // A character cut off at the end, and a bad continuation byte.
        (b"y\xd0", &[Char('y')]),
        (b"\xd0yz", &[Char('y'), Char('z')]),
    ];
    for (bytes, keys) in table {
        assert_eq!(decode(bytes), *keys, "{bytes:?}");
    }
}

#[test]
fn a_chunk_split_inside_a_sequence_loses_only_that_sequence() {
    // The second chunk is read as plain text: decoding keeps no state between chunks.
    assert_eq!(decode(b"\x1b["), []);
    assert_eq!(decode(b"A"), [Char('A')]);
}
