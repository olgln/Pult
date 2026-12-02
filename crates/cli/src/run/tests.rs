//! Tests for dispatch: usage errors and write failures turn into the right exit codes.

use std::io::{self, Write};
use std::process::ExitCode;

use super::run;
use crate::test_support::{Broken, args, ctx, run_captured};

#[test]
fn bad_arguments_exit_with_2_and_explain_on_stderr() {
    let (code, out, err) = run_captured(&["--nope"]);
    assert_eq!(code, ExitCode::from(2));
    assert!(out.is_empty());
    assert_eq!(err, "pult: unknown argument '--nope'\nTry 'pult --help'.\n");
    let (code, _, err) = run_captured(&["list", "--nope"]);
    assert_eq!(code, ExitCode::from(2));
    assert_eq!(err, "pult: unknown argument '--nope'\nTry 'pult --help'.\n");
}

#[test]
fn write_failure_is_reported_in_the_exit_code() {
    let mut err = Vec::new();
    assert_eq!(
        run(
            &args(&["--version"]),
            &ctx(None),
            &mut io::empty(),
            &mut Broken,
            &mut err
        ),
        ExitCode::FAILURE
    );
    assert_eq!(
        run(
            &args(&["--help"]),
            &ctx(None),
            &mut io::empty(),
            &mut Broken,
            &mut err
        ),
        ExitCode::FAILURE
    );
    assert!(err.is_empty());
}

#[test]
fn broken_stderr_still_exits_with_2() {
    let mut out = Vec::new();
    assert_eq!(
        run(
            &args(&["--nope"]),
            &ctx(None),
            &mut io::empty(),
            &mut out,
            &mut Broken
        ),
        ExitCode::from(2)
    );
    let mut broken = Broken;
    assert!(broken.flush().is_ok());
}

#[test]
fn bad_hooks_arguments_exit_with_2() {
    let (code, out, err) = run_captured(&["hooks"]);
    assert_eq!(code, ExitCode::from(2));
    assert!(out.is_empty());
    assert_eq!(
        err,
        "pult: missing sub-command: status, install or uninstall\nTry 'pult --help'.\n"
    );
    let (code, _, err) = run_captured(&["hooks", "install", "--force"]);
    assert_eq!(code, ExitCode::from(2));
    assert_eq!(
        err,
        "pult: unknown argument '--force'\nTry 'pult --help'.\n"
    );
}
