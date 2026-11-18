//! `pult-core`: everything Pult knows about Claude Code sessions, testable without a window.
//!
//! The app and the `pult` CLI both call into this crate, so they always give the same
//! answer about a session. The areas, from the top down:
//!
//! - [`launch`]: what a click on a session does and carrying it out; never a second copy.
//! - [`sessions`]: one row per conversation, merged from history, processes and tmux.
//! - [`history`]: what Claude Code's transcript files say, indexed and cached.
//! - [`processes`]: Claude Code's registry of running processes and whether each is alive.
//! - [`tmux`]: tmux through argument vectors; owned sessions, listing, attaching.
//! - `time`: calendar arithmetic and the two time formats Pult reads (crate-internal).
//! - [`log`]: log lines that start with a local timestamp.
//! - [`testing`]: helpers for tests only (the `testing` feature), never in a build.
//!
//! Dependencies point one way: `launch` → `sessions` → `history` / `processes` / `tmux` →
//! `time` / `log`. An area may use any area below it, never one above; `testing` may use all.

pub mod history;
pub mod launch;
pub mod log;
pub mod processes;
pub mod sessions;
#[cfg(any(test, feature = "testing"))]
pub mod testing;
mod time;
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
