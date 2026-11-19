//! Tests for the `require_*` helpers and the launcher a context builds.

use std::path::{Path, PathBuf};

use pult_core::tmux::Tmux;

use super::*;
use crate::test_support::ctx;

#[test]
fn require_home_and_tmux_explain_what_is_missing() {
    let mut err = Vec::new();
    let bare = ctx(None);
    assert!(bare.require_home(&mut err).is_none());
    assert!(bare.require_tmux(&mut err).is_none());
    assert_eq!(
        String::from_utf8(err).unwrap(),
        "pult: HOME is not set\npult: tmux not found. Install it: brew install tmux\n"
    );
    let mut err = Vec::new();
    let full = Context {
        tmux: Some(Tmux::new("tmux")),
        ..ctx(Some(Path::new("/h")))
    };
    assert_eq!(full.require_home(&mut err), Some(Path::new("/h")));
    assert_eq!(full.require_tmux(&mut err), Some(&Tmux::new("tmux")));
    assert!(err.is_empty());
}

#[test]
fn require_cwd_explains_that_the_folder_cannot_be_read() {
    let mut err = Vec::new();
    assert!(ctx(None).require_cwd(&mut err).is_none());
    assert_eq!(err, b"pult: Cannot read the current folder.\n");
    let mut err = Vec::new();
    let here = Context {
        cwd: Some(PathBuf::from("/w")),
        ..ctx(None)
    };
    assert_eq!(here.require_cwd(&mut err), Some(Path::new("/w")));
    assert!(err.is_empty());
}

#[test]
fn the_launcher_starts_the_claude_found_or_nothing() {
    let tmux = Tmux::new("tmux");
    let with = |claude: Option<PathBuf>| Context {
        claude,
        ..ctx(None)
    };
    let found = with(Some(PathBuf::from("/opt/bin/claude")));
    assert_eq!(found.launcher(&tmux).program(), Some("/opt/bin/claude"));
    assert_eq!(with(None).launcher(&tmux).program(), None);
    // A program that could be read as an option is not used.
    let option = with(Some(PathBuf::from("-claude")));
    assert_eq!(option.launcher(&tmux).program(), None);
}

#[test]
fn a_claude_path_that_is_not_utf8_starts_nothing() {
    use std::ffi::OsStr;
    use std::os::unix::ffi::OsStrExt;
    let claude = PathBuf::from(OsStr::from_bytes(b"/opt/\xff/claude"));
    let ctx = Context {
        claude: Some(claude),
        ..ctx(None)
    };
    assert_eq!(ctx.launcher(&Tmux::new("tmux")).program(), None);
}
