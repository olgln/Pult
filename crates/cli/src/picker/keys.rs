//! Decoding what one read from a raw terminal gave into [`Key`]s.
//!
//! Each chunk is decoded on its own: a terminal sends an escape sequence in one write, so a
//! sequence cut off at the end of a chunk is dropped (and an `ESC` alone at the end is the
//! Escape key). Unknown sequences, `Alt`+key (`ESC` and a character), other control bytes
//! and bytes that are not UTF-8 are ignored.

/// A key the picker understands.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Key {
    Up,
    Down,
    PageUp,
    PageDown,
    Home,
    End,
    Enter,
    Escape,
    Backspace,
    CtrlC,
    /// Printable text.
    Char(char),
}

const ESC: u8 = 0x1b;

/// The keys in one chunk of terminal input.
pub fn decode(bytes: &[u8]) -> Vec<Key> {
    let mut keys = Vec::new();
    let mut i = 0;
    while i < bytes.len() {
        let (key, used) = match bytes[i] {
            ESC => escape(&bytes[i + 1..]),
            // `\r\n` is one Enter.
            b'\r' if bytes.get(i + 1) == Some(&b'\n') => (Some(Key::Enter), 2),
            b'\r' | b'\n' => (Some(Key::Enter), 1),
            0x7f | 0x08 => (Some(Key::Backspace), 1),
            0x03 => (Some(Key::CtrlC), 1),
            0x0e => (Some(Key::Down), 1),
            0x10 => (Some(Key::Up), 1),
            _ => text(&bytes[i..]),
        };
        keys.extend(key);
        i += used;
    }
    keys
}

/// What follows an `ESC`; the count includes the `ESC`.
fn escape(rest: &[u8]) -> (Option<Key>, usize) {
    match rest.first() {
        None | Some(&ESC) => (Some(Key::Escape), 1),
        Some(b'[') => csi(&rest[1..]),
        Some(b'O') => match rest.get(1) {
            Some(&last) => (ss3(last), 3),
            None => (None, 2),
        },
        // `Alt`+key: the `ESC` and the character it came with.
        Some(_) => (None, 1 + text(rest).1),
    }
}

/// `ESC O <last>`.
fn ss3(last: u8) -> Option<Key> {
    match last {
        b'A' => Some(Key::Up),
        b'B' => Some(Key::Down),
        b'H' => Some(Key::Home),
        b'F' => Some(Key::End),
        _ => None,
    }
}

/// `ESC [ <parameters> <final>`; the count includes `ESC [`.
fn csi(rest: &[u8]) -> (Option<Key>, usize) {
    let params = rest
        .iter()
        .take_while(|b| (0x20..0x40).contains(*b))
        .count();
    let Some(&last) = rest.get(params).filter(|b| (0x40..0x7f).contains(*b)) else {
        // Cut off, or broken by a byte that cannot end it: drop what was read.
        return (None, 2 + params);
    };
    let key = match (last, &rest[..params]) {
        (b'A', _) => Some(Key::Up),
        (b'B', _) => Some(Key::Down),
        (b'H', _) | (b'~', b"1" | b"7") => Some(Key::Home),
        (b'F', _) | (b'~', b"4" | b"8") => Some(Key::End),
        (b'~', b"5") => Some(Key::PageUp),
        (b'~', b"6") => Some(Key::PageDown),
        _ => None,
    };
    (key, 3 + params)
}

/// One UTF-8 character at the start of `bytes` (never empty): printable text gives
/// [`Key::Char`]; a control character or a byte that does not start valid UTF-8 nothing.
fn text(bytes: &[u8]) -> (Option<Key>, usize) {
    let len = match bytes[0] {
        0x00..=0x7f => 1,
        0xc2..=0xdf => 2,
        0xe0..=0xef => 3,
        0xf0..=0xf4 => 4,
        _ => return (None, 1),
    };
    let decoded = bytes
        .get(..len)
        .and_then(|raw| std::str::from_utf8(raw).ok())
        .and_then(|s| s.chars().next());
    match decoded {
        Some(c) if !c.is_control() => (Some(Key::Char(c)), len),
        Some(_) => (None, len),
        None => (None, 1),
    }
}

#[cfg(test)]
mod tests;
