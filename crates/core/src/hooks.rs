//! Claude Code hooks: what they tell Pult and how they are registered.
//!
//! - [`state`]: the status file the `pult hook` handler keeps for each conversation
//!   (`<home>/.pult/state/<session-id>.json`), from the hook's input to the stored record.
//! - [`settings`]: adding Pult's entries to, and removing them from, the `hooks` section of
//!   Claude Code's `settings.json`, leaving everything else in the file as it was.
//! - [`second_copy`]: the warning on `SessionStart` when the conversation already runs in
//!   another live `claude` process.
//! - `event`: the event names Pult knows ([`HookEvent`]).

mod event;
pub mod second_copy;
pub mod settings;
pub mod state;

pub use event::HookEvent;
