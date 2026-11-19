//! `pult hooks install | uninstall [--yes]`.

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::process::ExitCode;

use pult_core::hooks::settings::{self, Action, HOOK_COMMAND};

use super::{EXE_BYTES, Setup, display, foreign};
use crate::test_support::tree;

const CLOSING: &str =
    "Running sessions pick up the change by themselves within a few seconds, or after a restart.\n";

fn mode(path: &std::path::Path) -> u32 {
    fs::metadata(path).unwrap().permissions().mode() & 0o7777
}

/// Runs `list`, expects success and an empty stderr, returns stdout.
fn ok(setup: &Setup, list: &[&str]) -> String {
    let (code, out, err) = setup.hooks(list);
    assert_eq!(code, ExitCode::SUCCESS, "{err}");
    assert!(err.is_empty(), "{err}");
    out
}

/// Runs `list`, expects failure, an empty stdout and nothing written; returns stderr.
fn refused(setup: &Setup, list: &[&str]) -> String {
    let before = tree(setup.home.path());
    let (code, out, err) = setup.hooks(list);
    assert_eq!(code, ExitCode::FAILURE);
    assert!(out.is_empty(), "{out}");
    assert_eq!(tree(setup.home.path()), before, "nothing written");
    err
}

#[test]
fn install_dry_run_in_an_empty_home_writes_nothing() {
    let setup = Setup::new();
    let out = ok(&setup, &["install"]);
    let places = setup.places();
    let plan = settings::plan(&places.settings, Action::Install).unwrap();
    assert_eq!(
        out,
        format!(
            "Settings file: {}\nChange:\n{}Backup: none, the file does not exist yet\n\
             Handler binary: would be copied to {}\n\
             Nothing was written. Run 'pult hooks install --yes' to apply.\n",
            display(&places.settings),
            plan.diff(),
            display(&places.binary)
        )
    );
    assert!(out.contains(HOOK_COMMAND), "{out}");
    assert!(tree(setup.home.path()).is_empty());
}

#[test]
fn install_dry_run_names_the_backup_and_writes_nothing() {
    let setup = Setup::with_settings(&foreign());
    let before = tree(setup.home.path());
    let out = ok(&setup, &["install"]);
    assert!(out.contains("\n+ "), "{out}");
    assert!(
        out.contains(&format!("\nBackup: {}\n", display(&setup.backup()))),
        "{out}"
    );
    assert_eq!(tree(setup.home.path()), before);
}

#[test]
fn install_writes_settings_backup_and_binary() {
    let text = foreign();
    let setup = Setup::with_settings(&text);
    let places = setup.places();
    let plan = settings::plan(&places.settings, Action::Install).unwrap();
    let out = ok(&setup, &["install", "--yes"]);
    assert_eq!(
        out,
        format!(
            "Settings file: {}\nChange:\n{}Backup: {}\nHandler binary: copied to {}\n{CLOSING}",
            display(&places.settings),
            plan.diff(),
            display(&setup.backup()),
            display(&places.binary)
        )
    );
    assert_eq!(setup.settings(), plan.after);
    assert_eq!(fs::read_to_string(setup.backup()).unwrap(), text);
    assert_eq!(fs::read(&places.binary).unwrap(), EXE_BYTES);
    assert_eq!(mode(&places.binary), 0o755);
    let bin_dir = places.binary.parent().unwrap();
    assert_eq!(
        fs::read_dir(bin_dir).unwrap().count(),
        1,
        "no temp file left"
    );
}

#[test]
fn install_in_an_empty_home_creates_the_settings() {
    let setup = Setup::new();
    let out = ok(&setup, &["install", "--yes"]);
    assert!(
        out.contains("\nBackup: none, the file did not exist\n"),
        "{out}"
    );
    assert!(out.ends_with(CLOSING), "{out}");
    assert!(setup.settings().contains(HOOK_COMMAND));
    assert!(setup.places().binary.is_file());
}

#[test]
fn installing_again_only_refreshes_the_binary() {
    let setup = Setup::with_settings(&foreign());
    ok(&setup, &["install", "--yes"]);
    let installed = setup.settings();
    let places = setup.places();

    let before = tree(setup.home.path());
    assert_eq!(
        ok(&setup, &["install"]),
        format!(
            "Pult hooks are already installed in {}.\nNothing was written. Run 'pult hooks \
             install --yes' to refresh the handler binary at {}.\n",
            display(&places.settings),
            display(&places.binary)
        )
    );
    assert_eq!(tree(setup.home.path()), before);

    fs::write(&setup.exe, b"newer program").unwrap();
    assert_eq!(
        ok(&setup, &["install", "--yes"]),
        format!(
            "Pult hooks are already installed in {}.\nHandler binary: copied to {}\n",
            display(&places.settings),
            display(&places.binary)
        )
    );
    assert_eq!(setup.settings(), installed);
    assert_eq!(fs::read(&places.binary).unwrap(), b"newer program");
}

#[test]
fn uninstall_round_trips_to_the_original_bytes_and_keeps_the_binary() {
    let text = foreign();
    let setup = Setup::with_settings(&text);
    ok(&setup, &["install", "--yes"]);
    let places = setup.places();

    let before = tree(setup.home.path());
    let out = ok(&setup, &["uninstall"]);
    assert!(out.contains("\n- "), "{out}");
    assert!(
        out.ends_with(&format!(
            "Handler binary: {} would be left in place\n\
             Nothing was written. Run 'pult hooks uninstall --yes' to apply.\n",
            display(&places.binary)
        )),
        "{out}"
    );
    assert_eq!(tree(setup.home.path()), before);

    // The install's backup has the same stamp; move it away so this one can be made.
    fs::rename(setup.backup(), setup.backup().with_extension("first")).unwrap();
    let out = ok(&setup, &["uninstall", "--yes"]);
    assert!(
        out.ends_with(&format!(
            "Handler binary: {} was left in place\n{CLOSING}",
            display(&places.binary)
        )),
        "{out}"
    );
    assert_eq!(setup.settings(), text, "byte for byte the original");
    assert!(places.binary.is_file());
}

#[test]
fn uninstall_without_hooks_has_nothing_to_remove() {
    let setup = Setup::with_settings(&foreign());
    let before = tree(setup.home.path());
    let places = setup.places();
    let none = format!(
        "Pult hooks are not installed in {}; nothing to remove.\n",
        display(&places.settings)
    );
    assert_eq!(
        ok(&setup, &["uninstall"]),
        format!("{none}Nothing was written.\n")
    );
    assert_eq!(
        ok(&setup, &["uninstall", "--yes"]),
        format!(
            "{none}Handler binary: {} was left in place\n",
            display(&places.binary)
        )
    );
    assert_eq!(tree(setup.home.path()), before);
}

#[test]
fn invalid_settings_are_refused_and_untouched() {
    for list in [
        &["install"][..],
        &["install", "--yes"],
        &["uninstall"],
        &["uninstall", "--yes"],
    ] {
        let setup = Setup::with_settings("{\"model\": ");
        let err = refused(&setup, list);
        assert!(
            err.starts_with("pult: the settings file is not valid JSON: "),
            "{err}"
        );
    }
}

#[test]
fn install_without_a_known_program_writes_nothing() {
    let setup = Setup::with_settings(&foreign());
    let mut ctx = setup.ctx();
    ctx.exe = None;
    let before = tree(setup.home.path());
    let (code, out, err) = setup.hooks_in(&ctx, &["install", "--yes"]);
    assert_eq!(code, ExitCode::FAILURE);
    assert!(out.is_empty());
    assert_eq!(
        err,
        "pult: cannot find the running pult program to install as the handler\n"
    );
    assert_eq!(tree(setup.home.path()), before);
}

#[test]
fn a_failed_copy_leaves_the_settings_alone() {
    let setup = Setup::with_settings(&foreign());
    let places = setup.places();
    // A file where the `bin` folder should be.
    fs::create_dir_all(places.binary.parent().unwrap().parent().unwrap()).unwrap();
    fs::write(places.binary.parent().unwrap(), "in the way").unwrap();
    let err = refused(&setup, &["install", "--yes"]);
    assert!(
        err.starts_with(&format!(
            "pult: cannot install the handler binary at {}: ",
            display(&places.binary)
        )),
        "{err}"
    );
}

#[test]
fn a_failed_settings_write_after_the_copy_says_so() {
    let text = foreign();
    let setup = Setup::with_settings(&text);
    // A backup with this stamp exists already, so the settings cannot be written.
    fs::write(setup.backup(), "older backup").unwrap();
    let places = setup.places();
    let (code, out, err) = setup.hooks(&["install", "--yes"]);
    assert_eq!(code, ExitCode::FAILURE);
    assert!(out.is_empty());
    assert_eq!(
        err,
        format!(
            "pult: a backup already exists at {}; the handler binary was installed at {}, \
             but the settings were not changed\n",
            display(&setup.backup()),
            display(&places.binary)
        )
    );
    assert_eq!(setup.settings(), text);
    assert!(places.binary.is_file());

    // Uninstall has no binary to mention.
    fs::remove_file(setup.backup()).unwrap();
    ok(&setup, &["install", "--yes"]);
    let (code, _, err) = setup.hooks(&["uninstall", "--yes"]);
    assert_eq!(code, ExitCode::FAILURE);
    assert_eq!(
        err,
        format!(
            "pult: a backup already exists at {}\n",
            display(&setup.backup())
        )
    );
}
