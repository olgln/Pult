//! tmux, driven with argument vectors only (never shell strings).
//!
//! Every call goes through a [`Tmux`] handle. A handle names the server: the user's default
//! server, or a private one (`-L <socket>`) so tests never touch the user's sessions.
//! Targets always use tmux's exact-match form (`=name`), because a bare `-t pult` would also
//! match `pult-dev` by prefix.
//!
//! Pult owns a session only when its name has the [`OWNED_PREFIX`] **and** it carries the
//! [`OWNED_OPTION`] (PLAN §5.1). Owned sessions get `status off` and `window-size latest`;
//! the user's `~/.tmux.conf` is never edited.
//!
//! `name` checks session names; `client` holds the handle, its errors and [`locate`];
//! `list` reads a server's sessions; `create` starts owned sessions and attaches to them.

mod client;
mod create;
mod list;
mod name;

pub use client::{NESTING_VARS, Tmux, TmuxError, locate};
pub use create::{RESUME_FORMAT, ResumeTag, parse_resume_tags};
pub use list::{LIST_FORMAT, SessionInfo, is_no_server, next_owned_name, parse_sessions};
pub use name::{MAX_NAME_LEN, SessionName};

/// Name prefix of the sessions Pult starts: `pult-1`, `pult-2`, …
pub const OWNED_PREFIX: &str = "pult-";
/// The user option Pult sets on its own sessions.
pub const OWNED_OPTION: &str = "@pult_owned";
/// The user option on an owned session started to resume a conversation: its id. Only the
/// launcher's startup guard reads it; which conversation a pane runs comes from the registry.
pub const RESUME_OPTION: &str = "@pult_resume";

#[cfg(test)]
mod tests;
