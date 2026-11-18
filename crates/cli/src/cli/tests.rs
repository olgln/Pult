//! Tests for the argument parser and its error messages.

use super::*;
use crate::test_support::args;

#[test]
fn no_arguments_means_help() {
    assert_eq!(parse_args(&[]), Ok(Command::Help));
}

#[test]
fn help_flags() {
    for flag in ["-h", "--help", "help"] {
        assert_eq!(parse_args(&args(&[flag])), Ok(Command::Help), "{flag}");
    }
}

#[test]
fn version_flags() {
    for flag in ["-V", "--version", "version"] {
        assert_eq!(parse_args(&args(&[flag])), Ok(Command::Version), "{flag}");
    }
}

#[test]
fn list_and_its_flag() {
    assert_eq!(
        parse_args(&args(&["list"])),
        Ok(Command::List { json: false })
    );
    assert_eq!(
        parse_args(&args(&["list", "--json"])),
        Ok(Command::List { json: true })
    );
}

#[test]
fn bad_list_arguments() {
    assert_eq!(
        parse_args(&args(&["list", "--yaml"])),
        Err(ArgError::Unknown("--yaml".into()))
    );
    assert_eq!(
        parse_args(&args(&["list", "--json", "--json"])),
        Err(ArgError::TooMany)
    );
    assert_eq!(
        parse_args(&args(&["--json", "list"])),
        Err(ArgError::TooMany)
    );
    assert_eq!(
        parse_args(&args(&["--json"])),
        Err(ArgError::Unknown("--json".into()))
    );
}

#[test]
fn unknown_argument_is_an_error() {
    assert_eq!(
        parse_args(&args(&["--frobnicate"])),
        Err(ArgError::Unknown("--frobnicate".into()))
    );
}

#[test]
fn more_than_one_argument_is_an_error() {
    assert_eq!(
        parse_args(&args(&["--help", "--version"])),
        Err(ArgError::TooMany)
    );
}

#[test]
fn error_messages() {
    assert_eq!(
        ArgError::Unknown("x".into()).to_string(),
        "unknown argument 'x'"
    );
    assert_eq!(ArgError::TooMany.to_string(), "too many arguments");
}
