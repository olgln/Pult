//! Claude Code hooks: what they tell Pult and how they are registered.
//!
//! - [`state`]: the status file the `pult hook` handler keeps for each conversation
//!   (`<home>/.pult/state/<session-id>.json`), from the hook's input to the stored record.
//! - [`settings`]: adding Pult's entries to, and removing them from, the `hooks` section of
//!   Claude Code's `settings.json`, leaving everything else in the file as it was.

pub mod settings;
pub mod state;
