//! Reads one Claude Code session history file (`<session-id>.jsonl`) into the few facts the
//! session list shows: the titles, the first prompt, the folder, the git branch, the time
//! of the last record, whether it holds any conversation and which session it was continued
//! in, and when.
//!
//! The file is Claude Code's internal format and changes between versions, so the parser is
//! lenient: it streams the file line by line, silently skips lines that are not JSON objects,
//! records of unknown type and fields of an unexpected type, and never panics. Only the
//! current line is held in memory. Per-line parsing lives in `record`, the rules for the
//! first prompt in `prompt`; finding the files and caching the result live in `index`.

mod prompt;
mod record;

use std::io::{self, BufRead};

use serde::{Deserialize, Serialize};

use crate::time;

/// Longest first prompt kept, in characters.
pub(crate) const PROMPT_CHARS: usize = 120;

/// A line buffer that grew past this size is dropped after use instead of reused.
const KEEP_BUFFER: usize = 1 << 20;

/// What one history file says about its session. Every field is optional: a file may be
/// empty, cut short or written by a Claude Code version with a different format.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct TranscriptMeta {
    /// The last `custom-title` record (set by `/rename`).
    pub custom_title: Option<String>,
    /// The last `ai-title` record (the title Claude Code generated).
    pub ai_title: Option<String>,
    /// The first prompt the person typed, on one line, trimmed, at most `PROMPT_CHARS`
    /// characters.
    pub first_prompt: Option<String>,
    /// The last working folder seen (`cwd` of a record, or a `relocated` record).
    pub cwd: Option<String>,
    /// The last git branch seen (`HEAD` when Claude Code saw a detached head).
    pub git_branch: Option<String>,
    /// The newest record timestamp, as written (RFC 3339).
    pub last_timestamp: Option<String>,
    /// Number of lines that were JSON objects, known type or not.
    pub records: u64,
    /// Number of `user` and `assistant` records; 0 for a file with no conversation (only
    /// titles, say).
    pub messages: u64,
    /// The session the conversation was moved on into (`continuedInSessionId` of the last
    /// `continued-in` record), e.g. a background session.
    #[serde(default)]
    pub continued_in: Option<String>,
    /// When that `continued-in` record was written, in milliseconds since the Unix epoch;
    /// `None` without one or when its `timestamp` does not parse.
    #[serde(default)]
    pub continued_at: Option<u64>,
}

/// Reads a whole history file from `reader`. Only I/O errors fail; bad lines are skipped.
pub(crate) fn read_meta(mut reader: impl BufRead) -> io::Result<TranscriptMeta> {
    let mut meta = TranscriptMeta::default();
    let mut line = Vec::new();
    while reader.read_until(b'\n', &mut line)? > 0 {
        meta.add_line(&line);
        line.clear();
        if line.capacity() > KEEP_BUFFER {
            line = Vec::new();
        }
    }
    Ok(meta)
}

/// Combines the result for the start of a file (`older`) with the result for the lines
/// appended after it (`newer`), as if the whole file had been read at once.
pub(crate) fn merge(older: TranscriptMeta, newer: TranscriptMeta) -> TranscriptMeta {
    // The target and the time come from the same record.
    let (continued_in, continued_at) = if newer.continued_in.is_some() {
        (newer.continued_in, newer.continued_at)
    } else {
        (older.continued_in, older.continued_at)
    };
    TranscriptMeta {
        custom_title: newer.custom_title.or(older.custom_title),
        ai_title: newer.ai_title.or(older.ai_title),
        first_prompt: older.first_prompt.or(newer.first_prompt),
        cwd: newer.cwd.or(older.cwd),
        git_branch: newer.git_branch.or(older.git_branch),
        last_timestamp: newest(older.last_timestamp, newer.last_timestamp),
        records: older.records.saturating_add(newer.records),
        messages: older.messages.saturating_add(newer.messages),
        continued_in,
        continued_at,
    }
}

impl TranscriptMeta {
    fn add_line(&mut self, line: &[u8]) {
        let Some(mut head) = record::parse_head(line) else {
            return;
        };
        self.records += 1;
        if matches!(head.kind.as_deref(), Some("user" | "assistant")) {
            self.messages += 1;
        }
        let at = head.timestamp.as_deref().and_then(time::rfc3339_ms);
        if head.timestamp.is_some() {
            self.last_timestamp = newest(self.last_timestamp.take(), head.timestamp.take());
        }
        if head.cwd.is_some() {
            self.cwd = head.cwd.take();
        }
        if head.git_branch.is_some() {
            self.git_branch = head.git_branch.take();
        }
        match head.kind.as_deref() {
            Some("custom-title") if head.custom_title.is_some() => {
                self.custom_title = head.custom_title;
            }
            Some("ai-title") if head.ai_title.is_some() => self.ai_title = head.ai_title,
            Some("relocated") if head.relocated_cwd.is_some() => self.cwd = head.relocated_cwd,
            Some("continued-in") if head.continued_in_session_id.is_some() => {
                self.continued_in = head.continued_in_session_id;
                self.continued_at = at;
            }
            Some("user") if self.first_prompt.is_none() && prompt::is_typed_record(&head) => {
                self.first_prompt = prompt::typed_prompt(line);
            }
            _ => {}
        }
    }
}

/// The later of two timestamps; one that does not parse loses to one that does.
fn newest(a: Option<String>, b: Option<String>) -> Option<String> {
    let key_a = a.as_deref().and_then(time::rfc3339);
    let key_b = b.as_deref().and_then(time::rfc3339);
    match (key_a, key_b) {
        (_, None) => a,
        (None, Some(_)) => b,
        (Some(x), Some(y)) => {
            if y > x {
                b
            } else {
                a
            }
        }
    }
}

#[cfg(test)]
mod tests;
