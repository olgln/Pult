//! Tests for the argument parser and its error messages.

use super::*;
use crate::test_support::args;

#[test]
fn no_arguments_open_the_picker() {
    assert_eq!(parse_args(&[]), Ok(Command::Pick));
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

#[test]
fn hook_ignores_whatever_follows() {
    assert_eq!(parse_args(&args(&["hook"])), Ok(Command::Hook));
    assert_eq!(
        parse_args(&args(&["hook", "--anything", "at", "all"])),
        Ok(Command::Hook)
    );
}

#[test]
fn hooks_sub_commands() {
    let change = |action, yes| Ok(Command::Hooks(Hooks::Change { action, yes }));
    assert_eq!(
        parse_args(&args(&["hooks", "status"])),
        Ok(Command::Hooks(Hooks::Status))
    );
    assert_eq!(
        parse_args(&args(&["hooks", "install"])),
        change(Action::Install, false)
    );
    assert_eq!(
        parse_args(&args(&["hooks", "install", "--yes"])),
        change(Action::Install, true)
    );
    assert_eq!(
        parse_args(&args(&["hooks", "uninstall"])),
        change(Action::Uninstall, false)
    );
    assert_eq!(
        parse_args(&args(&["hooks", "uninstall", "--yes"])),
        change(Action::Uninstall, true)
    );
}

#[test]
fn bad_hooks_arguments() {
    let unknown = |arg: &str| Err(ArgError::Unknown(arg.into()));
    assert_eq!(
        parse_args(&args(&["hooks"])),
        Err(ArgError::Missing(HOOKS_SUBCOMMANDS))
    );
    assert_eq!(parse_args(&args(&["hooks", "enable"])), unknown("enable"));
    assert_eq!(parse_args(&args(&["hooks", "--yes"])), unknown("--yes"));
    assert_eq!(
        parse_args(&args(&["hooks", "status", "--yes"])),
        unknown("--yes")
    );
    assert_eq!(
        parse_args(&args(&["hooks", "status", "a", "b"])),
        Err(ArgError::TooMany)
    );
    assert_eq!(
        parse_args(&args(&["hooks", "install", "-y"])),
        unknown("-y")
    );
    assert_eq!(
        parse_args(&args(&["hooks", "uninstall", "--yes", "--yes"])),
        Err(ArgError::TooMany)
    );
    assert_eq!(
        ArgError::Missing("sub-command").to_string(),
        "missing sub-command"
    );
}

#[test]
fn attach_takes_one_target() {
    assert_eq!(
        parse_args(&args(&["attach", "3"])),
        Ok(Command::Attach { target: "3".into() })
    );
    assert_eq!(
        parse_args(&args(&["attach"])),
        Err(ArgError::Missing(ATTACH_TARGET))
    );
    assert_eq!(
        parse_args(&args(&["attach", "3", "4"])),
        Err(ArgError::TooMany)
    );
}

#[test]
fn new_passes_everything_after_the_dashes_untouched() {
    let new = |extra: &[&str]| Ok(Command::New { extra: args(extra) });
    assert_eq!(parse_args(&args(&["new"])), new(&[]));
    assert_eq!(parse_args(&args(&["new", "--"])), new(&[]));
    assert_eq!(
        parse_args(&args(&["new", "--", "--model", "x", "--", "-c"])),
        new(&["--model", "x", "--", "-c"])
    );
    assert_eq!(
        parse_args(&args(&["new", "--model", "--"])),
        Err(ArgError::Unknown("--model".into()))
    );
}

#[test]
fn pick_takes_no_arguments() {
    assert_eq!(parse_args(&args(&["pick"])), Ok(Command::Pick));
    assert_eq!(
        parse_args(&args(&["pick", "x"])),
        Err(ArgError::Unknown("x".into()))
    );
}
