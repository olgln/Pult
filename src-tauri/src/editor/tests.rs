//! "Open in VS Code" with stand-in programs: never the real VS Code or clipboard. The
//! stand-ins record their arguments or their input in a temp folder.

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};

use pult_core::sessions::{Place, Session};
use pult_core::testing::{TempDir, session_row};
use serde_json::json;

use super::{
    EditorHandoff, FOLDER_GONE, NO_FOLDER, NOT_LISTED, OPEN_FAILED, Programs, copy_text, hand_off,
    open_folder, open_in_editor, project_folder,
};
use crate::sessions::SessionFeed;
use crate::test_support::TempHome;

const ID: &str = "aaaaaaaa-0000-4000-8000-000000000001";

/// A temp folder with a project folder (its name has a space and shell metacharacters), a
/// stand-in opener recording its arguments and a stand-in clipboard recording its input.
struct World {
    dir: TempDir,
    opener: String,
    clipboard: String,
}

impl World {
    fn new() -> Self {
        let dir = TempDir::new("editor");
        fs::create_dir_all(dir.path().join("my project $x;'q'")).unwrap();
        let args = dir.path().join("args");
        let input = dir.path().join("input");
        let opener = script(
            dir.path(),
            "open",
            &format!(
                "for a in \"$@\"; do echo \"$a\"; done > '{}'",
                args.display()
            ),
        );
        let clipboard = script(
            dir.path(),
            "pbcopy",
            &format!("/bin/cat > '{}'", input.display()),
        );
        World {
            dir,
            opener,
            clipboard,
        }
    }

    fn project(&self) -> PathBuf {
        self.dir.path().join("my project $x;'q'")
    }

    fn programs(&self) -> Programs<'_> {
        Programs {
            opener: &self.opener,
            clipboard: &self.clipboard,
        }
    }

    /// The opener's arguments, one per line, or `None` when it did not run.
    fn args(&self) -> Option<String> {
        fs::read_to_string(self.dir.path().join("args")).ok()
    }

    /// What the clipboard got, or `None` when it did not run.
    fn input(&self) -> Option<String> {
        fs::read_to_string(self.dir.path().join("input")).ok()
    }

    /// A session in the project folder, live in the owned tmux session `pult-3`.
    fn owned(&self) -> Session {
        Session {
            cwd: Some(self.project().display().to_string()),
            place: Some(Place::Pult),
            tmux_session: Some("pult-3".into()),
            ..session_row(ID)
        }
    }
}

fn script(dir: &Path, name: &str, body: &str) -> String {
    let path = dir.join(name);
    fs::write(&path, format!("#!/bin/sh\n{body}\n")).unwrap();
    fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).unwrap();
    path.display().to_string()
}

fn in_folder(cwd: Option<&str>) -> Session {
    Session {
        cwd: cwd.map(str::to_string),
        ..session_row(ID)
    }
}

#[test]
fn the_folder_must_be_known_absolute_and_present() {
    let w = World::new();
    let project = w.project().display().to_string();
    assert_eq!(project_folder(&in_folder(None)), Err(NO_FOLDER.into()));
    assert_eq!(
        project_folder(&in_folder(Some("project"))),
        Err(NO_FOLDER.into())
    );
    let gone = w.dir.path().join("gone").display().to_string();
    assert_eq!(
        project_folder(&in_folder(Some(&gone))),
        Err(FOLDER_GONE.into())
    );
    let file = w.dir.path().join("args");
    fs::write(&file, "").unwrap();
    let file = file.display().to_string();
    assert_eq!(
        project_folder(&in_folder(Some(&file))),
        Err(FOLDER_GONE.into())
    );
    let session = in_folder(Some(&project));
    assert_eq!(project_folder(&session), Ok(w.project().as_path()));
}

#[test]
fn nothing_runs_without_a_folder() {
    let w = World::new();
    for cwd in [None, Some("relative")] {
        let session = Session {
            cwd: cwd.map(str::to_string),
            ..w.owned()
        };
        assert_eq!(hand_off(&session, w.programs()), Err(NO_FOLDER.into()));
    }
    assert_eq!((w.args(), w.input()), (None, None));
}

#[test]
fn opens_the_folder_and_copies_the_hint() {
    let w = World::new();
    let copied = Some("pult attach 3".to_string());
    assert_eq!(
        hand_off(&w.owned(), w.programs()),
        Ok(EditorHandoff { copied })
    );
    let expected = format!("-a\nVisual Studio Code\n{}\n", w.project().display());
    assert_eq!(w.args(), Some(expected));
    assert_eq!(w.input().as_deref(), Some("pult attach 3"));
}

#[test]
fn a_session_without_a_hint_copies_nothing() {
    let w = World::new();
    let session = Session {
        place: Some(Place::Terminal),
        ..w.owned()
    };
    let none = EditorHandoff { copied: None };
    assert_eq!(hand_off(&session, w.programs()), Ok(none));
    assert!(w.args().is_some());
    assert_eq!(w.input(), None);
}

#[test]
fn a_failing_clipboard_still_opens_the_folder() {
    let w = World::new();
    for clipboard in ["/usr/bin/false", "/nonexistent/pbcopy"] {
        let programs = Programs {
            clipboard,
            ..w.programs()
        };
        let none = EditorHandoff { copied: None };
        assert_eq!(hand_off(&w.owned(), programs), Ok(none), "{clipboard}");
    }
    assert!(w.args().is_some());
}

#[test]
fn a_failing_opener_is_reported_and_copies_nothing() {
    let w = World::new();
    for opener in ["/usr/bin/false", "/nonexistent/open"] {
        let programs = Programs {
            opener,
            ..w.programs()
        };
        assert_eq!(hand_off(&w.owned(), programs), Err(OPEN_FAILED.into()));
    }
    assert_eq!(w.input(), None);
}

#[test]
fn program_failures_carry_a_detail() {
    let folder = Path::new("/");
    let exited = open_folder("/usr/bin/false", folder).unwrap_err();
    assert!(exited.starts_with("/usr/bin/false exited with"), "{exited}");
    let missing = open_folder("/nonexistent/open", folder).unwrap_err();
    assert!(missing.starts_with("/nonexistent/open: "), "{missing}");
    assert_eq!(copy_text("/usr/bin/true", "x"), Ok(()));
    let exited = copy_text("/usr/bin/false", "x").unwrap_err();
    assert!(exited.starts_with("/usr/bin/false exited with"), "{exited}");
    let missing = copy_text("/nonexistent/pbcopy", "x").unwrap_err();
    assert!(missing.starts_with("/nonexistent/pbcopy: "), "{missing}");
}

#[test]
fn the_handoff_serialises_as_the_ui_reads_it() {
    let copied = EditorHandoff {
        copied: Some("pult attach 3".into()),
    };
    let value = serde_json::to_value(copied).unwrap();
    assert_eq!(value, json!({ "copied": "pult attach 3" }));
    let none = serde_json::to_value(EditorHandoff { copied: None }).unwrap();
    assert_eq!(none, json!({ "copied": null }));
}

#[test]
fn a_session_not_in_the_list_is_refused() {
    let home = TempHome::empty();
    let feed = SessionFeed::new(home.paths(), None);
    assert_eq!(open_in_editor(&feed, ID), Err(NOT_LISTED.into()));
}
