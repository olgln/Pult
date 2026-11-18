//! Building the state: the launcher uses the `claude` it finds, or starts nothing.

use std::path::{Path, PathBuf};

use pult_core::tmux::Tmux;

use super::{AppState, launcher_for};

#[test]
fn the_launcher_uses_the_claude_it_finds_or_starts_nothing() {
    let tmux = Tmux::new("/nonexistent/tmux");
    let found = launcher_for(tmux.clone(), Some(Path::new("/opt/x/claude")));
    assert_eq!(found.program(), Some("/opt/x/claude"));
    assert_eq!(launcher_for(tmux.clone(), None).program(), None);
    // A path that reads as an option is never started.
    assert_eq!(launcher_for(tmux, Some(Path::new("-c"))).program(), None);

    let empty = std::ffi::OsString::new();
    let state = AppState::new(Some(&empty), PathBuf::from("/nonexistent-home"));
    assert_eq!(state.attach.home, PathBuf::from("/nonexistent-home"));
    assert_eq!(
        state.feed.paths().registry_dir,
        Path::new("/nonexistent-home/.claude/sessions")
    );
    let program = state.launcher.program().map(PathBuf::from);
    assert!(
        program.as_deref().is_none_or(Path::is_absolute),
        "{program:?}"
    );
}
