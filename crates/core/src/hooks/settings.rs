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
//!
//! The files themselves: Claude Code's settings at [`settings_path`] and the handler
//! [`HOOK_COMMAND`] runs, at [`handler_path`].

pub mod edit;
pub mod file;
pub mod render;

pub use edit::{EVENTS, EditError, HOOK_COMMAND, Installed, group, install, installed, uninstall};
pub use file::{Action, FileError, Plan, apply, backup_path, plan};
pub use render::{diff, render};

use std::path::{Path, PathBuf};

/// Claude Code's user settings: `<home>/.claude/settings.json`.
pub fn settings_path(home: &Path) -> PathBuf {
    home.join(".claude").join("settings.json")
}

/// The program [`HOOK_COMMAND`] runs: `<home>/.pult/bin/pult`.
pub fn handler_path(home: &Path) -> PathBuf {
    home.join(".pult").join("bin").join("pult")
}

#[cfg(test)]
mod tests;
