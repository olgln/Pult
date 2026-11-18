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
    assert!(out.contains("Usage: pult [OPTION]"));
    assert!(out.contains("pult list [--json]"));
    assert!(out.contains("list --json"));
    assert!(out.contains("-h, --help"));
    assert!(out.contains("-V, --version"));
    assert!(err.is_empty());
}
