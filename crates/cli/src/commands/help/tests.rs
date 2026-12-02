//! Tests for `pult --help` and `pult --version`, run through the command line.

use std::process::ExitCode;

use crate::test_support::run_captured;

#[test]
fn version_prints_name_and_version() {
    let (code, out, err) = run_captured(&["--version"]);
    assert_eq!(code, ExitCode::SUCCESS);
    assert_eq!(out, format!("pult {}\n", pult_core::version()));
    assert!(err.is_empty());
}

#[test]
fn help_lists_the_commands_and_options() {
    let (code, out, err) = run_captured(&["--help"]);
    assert_eq!(code, ExitCode::SUCCESS);
    assert!(out.starts_with(&format!("pult {}\n", pult_core::version())));
    assert!(out.contains("Usage: pult [pick]\n"));
    assert!(out.contains("pick               Choose a session"));
    assert!(out.contains("\n       pult hook\n"));
    assert!(out.contains("Picker keys: arrows, Ctrl-P/Ctrl-N, PgUp/PgDn, Home/End move;"));
    assert!(out.contains("Backspace deletes;"));
    assert!(out.contains("Esc clears the filter, then quits; Ctrl-C quits."));
    assert!(out.contains("pult list [--json]"));
    assert!(out.contains("list --json"));
    assert!(out.contains("-h, --help"));
    assert!(out.contains("-V, --version"));
    assert!(out.contains("pult hooks status | install [--yes] | uninstall [--yes]"));
    for line in ["hooks status ", "hooks install ", "hooks uninstall "] {
        assert!(out.contains(line), "{line}");
    }
    assert!(out.contains("hook               Used by Claude Code hooks; not for manual use"));
    assert!(out.contains("pult attach <number | id>"));
    assert!(out.contains("pult new [-- <claude flags>...]"));
    assert!(out.contains("attach <target>    Open a session in this terminal"));
    assert!(out.contains("\n                     pult-3) or a session id"));
    assert!(out.contains("new [-- flags]     Start a new conversation in this folder"));
    assert!(err.is_empty());
}
