//! Finding the `claude` program for an app that may have been started from Finder with a
//! minimal `PATH`.

use std::ffi::OsStr;
use std::path::{Path, PathBuf};

/// The program started for a conversation.
pub const DEFAULT_PROGRAM: &str = "claude";

/// Finds the `claude` program: the first executable among `claude` in each absolute `PATH`
/// entry, then the usual install places under `home`, then Homebrew's and `/usr/local`'s.
pub fn locate_claude(path_var: Option<&OsStr>, home: &Path) -> Option<PathBuf> {
    first_executable(claude_candidates(path_var, home))
}

/// Every place [`locate_claude`] looks, in order.
pub fn claude_candidates(path_var: Option<&OsStr>, home: &Path) -> Vec<PathBuf> {
    let from_path = path_var
        .into_iter()
        .flat_map(std::env::split_paths)
        .filter(|dir| dir.is_absolute())
        .map(|dir| dir.join(DEFAULT_PROGRAM));
    let usual = [
        home.join(".local/bin/claude"),
        home.join(".claude/local/claude"),
        PathBuf::from("/opt/homebrew/bin/claude"),
        PathBuf::from("/usr/local/bin/claude"),
    ];
    from_path.chain(usual).collect()
}

/// The first candidate that is a file with an execute bit (symlinks are followed).
pub(super) fn first_executable(candidates: impl IntoIterator<Item = PathBuf>) -> Option<PathBuf> {
    use std::os::unix::fs::PermissionsExt;
    candidates.into_iter().find(|path| {
        path.metadata()
            .is_ok_and(|m| m.is_file() && m.permissions().mode() & 0o111 != 0)
    })
}
