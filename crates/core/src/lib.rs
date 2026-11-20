//! `pult-core`: everything Pult knows about Claude Code sessions, testable without a window.
//!
//! The app and the `pult` CLI both call into this crate, so they always give the same
//! answer about a session. The areas, from the top down:
//!
//! - [`launch`]: what a click on a session does and carrying it out; never a second copy.
//! - [`sessions`]: one row per conversation, merged from history, processes and tmux.
//! - [`hooks`]: what Claude Code's hooks report (status files) and their registration.
//! - [`history`]: what Claude Code's transcript files say, indexed and cached.
//! - [`processes`]: Claude Code's registry of running processes and whether each is alive.
//! - [`jobs`]: Claude Code's registry of background jobs: what each is doing and which
//!   conversation it is on.
//! - [`prefs`]: Pult's own preferences (`~/.pult/prefs.json`), not Claude Code's settings.
//! - [`tmux`]: tmux through argument vectors; owned sessions, listing, attaching.
//! - `atomic`: replacing a file so readers never see a part of it, and Pult's own small
//!   JSON files written and read leniently (crate-internal).
//! - `safe_id`: conversation ids safe as a file name or a key (crate-internal).
//! - `text`: whitespace collapsed and text cut to a length in characters (crate-internal).
//! - [`time`]: the clock in milliseconds, calendar arithmetic and the two time formats Pult
//!   reads.
//! - [`log`]: log lines that start with a local timestamp.
//! - [`login_env`]: `PATH` and `LANG` from the user's login shell, for an app started by
//!   launchd.
//! - [`testing`]: helpers for tests only (the `testing` feature), never in a build.
//!
//! Dependencies point one way: `launch` → `sessions` → `hooks` / `history` / `processes` / `jobs` / `tmux` →
//! `atomic` / `safe_id` / `text` / `time` / `log` / `login_env`. An area may use any area below it, never one above; `testing`
//! may use all.

mod atomic;
pub mod history;
pub mod hooks;
pub mod jobs;
pub mod launch;
pub mod log;
pub mod login_env;
pub mod prefs;
pub mod processes;
mod safe_id;
pub mod sessions;
#[cfg(any(test, feature = "testing"))]
pub mod testing;
mod text;
pub mod time;
pub mod tmux;

/// Version of Pult, shared by the app and the CLI (the workspace version).
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

/// Returns the Pult version string, e.g. `0.1.0`.
pub fn version() -> &'static str {
    VERSION
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn version_is_the_workspace_version() {
        assert_eq!(version(), env!("CARGO_PKG_VERSION"));
        assert_eq!(version(), VERSION);
    }

    #[test]
    fn version_is_semver_like() {
        let v = version();
        let parts: Vec<&str> = v.split('.').collect();
        assert_eq!(parts.len(), 3, "expected major.minor.patch, got {v}");
        for part in parts {
            assert!(part.parse::<u64>().is_ok(), "not a number: {part}");
        }
    }
}
