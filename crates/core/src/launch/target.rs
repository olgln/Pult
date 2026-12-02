//! The word after `pult attach`: an owned session's number or a conversation id. Pure, no I/O.
//!
//! A word of digits only is the number of an owned tmux session (`3` → `pult-3`), so an id
//! prefix made only of digits is not accepted; any other word is a plain id or id prefix of
//! at least [`MIN_PREFIX_LEN`] characters.

use std::fmt;

use super::id::is_valid_id;
use crate::sessions::Session;
use crate::tmux::{OWNED_PREFIX, SessionName};

/// The shortest id prefix accepted.
const MIN_PREFIX_LEN: usize = 4;

/// The most digits an owned session number may have.
const MAX_NUMBER_LEN: usize = 9;

/// What `pult attach <word>` points at.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AttachTarget {
    /// The owned tmux session `pult-<n>`.
    Owned(SessionName),
    /// A conversation, by its id or a prefix of it.
    Conversation(String),
}

/// Why a target cannot be used.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TargetError {
    /// The word is neither a session number nor a plain id prefix.
    Invalid,
    /// No conversation matches the id prefix.
    NotFound,
    /// This many conversations match the id prefix.
    Ambiguous(usize),
}

impl fmt::Display for TargetError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            TargetError::Invalid => write!(
                f,
                "Give a Pult session number (3 for {OWNED_PREFIX}3) or a session id \
                 (at least {MIN_PREFIX_LEN} characters)."
            ),
            TargetError::NotFound => f.write_str("No session matches this id."),
            TargetError::Ambiguous(count) => {
                write!(f, "{count} sessions match this id; give more of it.")
            }
        }
    }
}

impl std::error::Error for TargetError {}

impl AttachTarget {
    /// Reads the word after `pult attach`; see the module doc.
    pub fn parse(word: &str) -> Result<AttachTarget, TargetError> {
        if !word.is_empty() && word.chars().all(|c| c.is_ascii_digit()) {
            return owned(word).map(AttachTarget::Owned);
        }
        if word.len() >= MIN_PREFIX_LEN && is_valid_id(word) {
            return Ok(AttachTarget::Conversation(word.to_string()));
        }
        Err(TargetError::Invalid)
    }
}

/// `pult-<digits>` for a number without leading zeros and at most [`MAX_NUMBER_LEN`] digits.
fn owned(digits: &str) -> Result<SessionName, TargetError> {
    if digits.starts_with('0') || digits.len() > MAX_NUMBER_LEN {
        return Err(TargetError::Invalid);
    }
    digits
        .parse()
        .map(SessionName::owned)
        .or(Err(TargetError::Invalid))
}

/// The row whose id is `prefix`, else the only row whose id starts with it.
pub fn resolve_conversation<'a>(
    prefix: &str,
    rows: &'a [Session],
) -> Result<&'a Session, TargetError> {
    if let Some(row) = rows.iter().find(|row| row.id == prefix) {
        return Ok(row);
    }
    let mut matches = rows.iter().filter(|row| row.id.starts_with(prefix));
    match (matches.next(), matches.count()) {
        (Some(row), 0) => Ok(row),
        (Some(_), more) => Err(TargetError::Ambiguous(more + 1)),
        (None, _) => Err(TargetError::NotFound),
    }
}
