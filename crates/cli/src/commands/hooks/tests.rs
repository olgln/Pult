//! Tests for `pult hooks`: shared set-up, dispatch, failures and the backup stamp. The
//! sub-commands have their own files in `tests/`.

mod binary;
mod change;
mod status;

use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use pult_core::testing::{FakeProcesses, TempDir, fixture};

use super::{Places, stamp};
use crate::context::Context;
use crate::run::run;
use crate::test_support::{Broken, Home, STAMP, args, ctx, run_with};

/// The bytes of the stand-in for the running program.
const EXE_BYTES: &[u8] = b"#!/bin/sh\n# stand-in for the pult program\n";

/// A temp home and a stand-in program outside it.
struct Setup {
    home: Home,
    _exe_dir: TempDir,
    exe: PathBuf,
}

impl Setup {
    fn new() -> Self {
        let exe_dir = TempDir::new("cli-exe");
        let exe = exe_dir.path().join("pult");
        fs::write(&exe, EXE_BYTES).unwrap();
        Setup {
            home: Home::empty(),
            _exe_dir: exe_dir,
            exe,
        }
    }

    /// The home with `text` as Claude Code's settings.
    fn with_settings(text: &str) -> Self {
        let setup = Setup::new();
        let path = setup.places().settings;
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
        setup
    }

    fn places(&self) -> Places {
        Places::in_home(self.home.path())
    }

    fn ctx(&self) -> Context<FakeProcesses> {
        let mut ctx = ctx(Some(self.home.path()));
        ctx.exe = Some(self.exe.clone());
        ctx
    }

    /// Runs `pult hooks <list>`: exit code, stdout, stderr.
    fn hooks(&self, list: &[&str]) -> (ExitCode, String, String) {
        self.hooks_in(&self.ctx(), list)
    }

    fn hooks_in(&self, ctx: &Context<FakeProcesses>, list: &[&str]) -> (ExitCode, String, String) {
        let mut all = vec!["hooks"];
        all.extend_from_slice(list);
        run_with(ctx, &all, &mut io::empty())
    }

    fn settings(&self) -> String {
        fs::read_to_string(self.places().settings).unwrap()
    }

    /// Where the backup made at [`STAMP`] goes: beside the settings' real path.
    fn backup(&self) -> PathBuf {
        let dir = fs::canonicalize(self.places().settings.parent().unwrap()).unwrap();
        dir.join(format!("settings.json.pult-backup-{STAMP}"))
    }
}

/// The synthetic settings with someone else's hooks.
fn foreign() -> String {
    fs::read_to_string(fixture("settings/with_foreign_hooks.json")).unwrap()
}

fn display(path: &Path) -> String {
    path.display().to_string()
}

#[test]
fn without_home_every_sub_command_fails() {
    for list in [&["status"][..], &["install"], &["uninstall", "--yes"]] {
        let mut all = vec!["hooks"];
        all.extend_from_slice(list);
        let result = run_with(&ctx(None), &all, &mut io::empty());
        assert_eq!(
            result,
            (
                ExitCode::FAILURE,
                String::new(),
                "pult: HOME is not set\n".to_string()
            )
        );
    }
}

#[test]
fn a_broken_output_fails_without_a_message() {
    let setup = Setup::with_settings(&foreign());
    let lists = [
        &["hooks", "status"][..],
        &["hooks", "install"],
        &["hooks", "uninstall"],
        &["hooks", "install", "--yes"],
        &["hooks", "install"],
        &["hooks", "install", "--yes"],
    ];
    for list in lists {
        let mut err = Vec::new();
        let code = run(
            &args(list),
            &setup.ctx(),
            &mut io::empty(),
            &mut Broken,
            &mut err,
        );
        assert_eq!(code, ExitCode::FAILURE, "{list:?}");
        assert!(err.is_empty(), "{list:?}");
    }
}

#[test]
fn the_stamp_is_local_time() {
    let mut ctx = ctx(None);
    assert_eq!(stamp(&ctx), STAMP);
    ctx.utc_offset = || 3 * 3600;
    assert_eq!(stamp(&ctx), "20261119-150000");
    ctx.utc_offset = || -13 * 3600;
    assert_eq!(stamp(&ctx), "20261118-230000");
}
