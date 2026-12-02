//! The history side: what Claude Code's session files (`projects/*/<id>.jsonl`) say about
//! each conversation. [`transcript`] reads one file leniently; [`index`] finds every file and
//! keeps the results in a cache so unchanged files are not read again.

pub mod index;
pub mod transcript;

pub use index::{Index, IndexedSession, RefreshStats};
pub use transcript::TranscriptMeta;
