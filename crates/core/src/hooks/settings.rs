//! Pult's entries in the `hooks` section of Claude Code's `settings.json`.
//!
//! The file is the user's own configuration, so everything Pult does not own comes out with
//! the same meaning and in the same key order. Pult owns exactly the handlers whose
//! `command` is [`HOOK_COMMAND`]: one group per event in [`EVENTS`], appended after the
//! user's own groups.
//!
//! - [`edit`]: pure edits of the parsed JSON ([`install`], [`uninstall`], [`installed`]).
//! - [`render`](mod@render): the file's text format ([`render()`]) and a line [`diff`] to
//!   show the change.
//! - [`file`](mod@file): [`plan`] an edit of a file, then [`apply`] it after a backup,
//!   atomically, and only if the file did not change in between.

pub mod edit;
pub mod file;
pub mod render;

pub use edit::{
    EVENTS, EditError, HOOK_COMMAND, Installed, TIMEOUT_SECS, group, install, installed, uninstall,
};
pub use file::{Action, FileError, Plan, apply, plan};
pub use render::{diff, render};

#[cfg(test)]
mod tests;
