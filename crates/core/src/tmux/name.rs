//! Session names Pult is willing to pass to tmux, and the exact-match targets built from them.

use std::fmt;

use serde::{Serialize, Serializer};

use super::{OWNED_PREFIX, TmuxError};

/// The longest session or socket name Pult accepts.
const MAX_NAME_LEN: usize = 64;

/// True for names made of ASCII letters, digits, `-`, `_` and the `extra` characters, that
/// do not start with `-` and are at most [`MAX_NAME_LEN`] long.
pub(super) fn is_safe_name(name: &str, extra: &[char]) -> bool {
    !name.is_empty()
        && name.len() <= MAX_NAME_LEN
        && !name.starts_with('-')
        && name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_' || extra.contains(&c))
}

/// A session name that is safe to pass to tmux: ASCII letters, digits, `-` and `_`.
/// tmux itself forbids `:` and `.`; the rest is kept out so a name can never be read as
/// a flag, a target prefix (`$`, `@`, `%`, `=`) or a format.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct SessionName(String);

impl SessionName {
    pub fn new(name: &str) -> Result<Self, TmuxError> {
        if is_safe_name(name, &[]) {
            Ok(SessionName(name.to_string()))
        } else {
            Err(TmuxError::InvalidName(name.to_string()))
        }
    }

    /// The owned name `pult-<number>`; always safe, so it needs no check.
    pub(crate) fn owned(number: u64) -> Self {
        SessionName(format!("{OWNED_PREFIX}{number}"))
    }

    /// The `n` of a name of the owned form `pult-<n>`: one or more ASCII digits after the
    /// prefix (leading zeros allowed) that fit a `u64`; `None` for any other name. Says
    /// nothing about whether Pult owns the session (that needs the owned option too).
    pub fn owned_number(name: &str) -> Option<u64> {
        let digits = name.strip_prefix(OWNED_PREFIX)?;
        if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit()) {
            return None;
        }
        digits.parse().ok()
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// The exact-match target for `-t`, e.g. `=pult-1`.
    pub fn target(&self) -> String {
        format!("={}", self.0)
    }

    /// The exact-match target of the session's current window, e.g. `=pult-1:`; needed by
    /// `set-option`, which does not accept a bare `=name`.
    pub fn window_target(&self) -> String {
        format!("={}:", self.0)
    }
}

/// As JSON a session name is its plain text, e.g. `"pult-3"`.
impl Serialize for SessionName {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(&self.0)
    }
}

impl fmt::Display for SessionName {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}
