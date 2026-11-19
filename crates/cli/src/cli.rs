//! The command line: the [`Command`] it asks for, [`parse_args`], and how a command line
//! that could not be understood is reported (exit code [`EXIT_USAGE`]).

use std::fmt;
use std::io::{self, Write};
use std::process::ExitCode;

use pult_core::hooks::settings::Action;

/// Exit code for a command line that could not be understood.
pub const EXIT_USAGE: u8 = 2;

/// What the user asked for on the command line.
#[derive(Debug, PartialEq, Eq)]
pub enum Command {
    Help,
    Version,
    /// Print the session list, as JSON when `json` is set.
    List {
        json: bool,
    },
    /// Handle one Claude Code hook event from stdin (`pult hook`).
    Hook,
    /// Show or change Pult's hooks in Claude Code's settings (`pult hooks ...`).
    Hooks(Hooks),
    /// Connect to a Pult session number or a session id (`pult attach <target>`).
    Attach {
        target: String,
    },
    /// Start a new conversation here, passing `extra` to `claude` (`pult new -- ...`).
    New {
        extra: Vec<String>,
    },
    /// Choose a session, or a new one here, from a list (`pult pick`, or `pult` alone).
    Pick,
}

/// What `pult hooks` is asked to do.
#[derive(Debug, PartialEq, Eq)]
pub enum Hooks {
    Status,
    /// Install or uninstall; a dry run unless `yes` is set.
    Change {
        action: Action,
        yes: bool,
    },
}

/// A command line that could not be understood.
#[derive(Debug, PartialEq, Eq)]
pub enum ArgError {
    Unknown(String),
    TooMany,
    /// A sub-command is needed; the text says which ones there are.
    Missing(&'static str),
}

impl fmt::Display for ArgError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ArgError::Unknown(arg) => write!(f, "unknown argument '{arg}'"),
            ArgError::TooMany => write!(f, "too many arguments"),
            ArgError::Missing(what) => write!(f, "missing {what}"),
        }
    }
}

/// Parses the arguments that follow the program name.
pub fn parse_args(args: &[String]) -> Result<Command, ArgError> {
    match args {
        // `pult` alone opens the picker (PLAN §5.5).
        [] => Ok(Command::Pick),
        [first, rest @ ..] if first == "list" => Ok(Command::List {
            json: optional_flag(rest, "--json")?,
        }),
        // Claude Code may pass anything after `hook`; the handler never complains.
        [first, ..] if first == "hook" => Ok(Command::Hook),
        [first, rest @ ..] if first == "hooks" => parse_hooks(rest).map(Command::Hooks),
        [first, rest @ ..] if first == "attach" => match rest {
            [] => Err(ArgError::Missing(ATTACH_TARGET)),
            [target] => Ok(Command::Attach {
                target: target.clone(),
            }),
            _ => Err(ArgError::TooMany),
        },
        [first, rest @ ..] if first == "new" => match rest {
            [] => Ok(Command::New { extra: Vec::new() }),
            // Everything after `--` is claude's, untouched.
            [dashes, extra @ ..] if dashes == "--" => Ok(Command::New {
                extra: extra.to_vec(),
            }),
            [other, ..] => Err(ArgError::Unknown(other.clone())),
        },
        [first, rest @ ..] if first == "pick" => no_more(rest).map(|()| Command::Pick),
        [arg] => match arg.as_str() {
            "-h" | "--help" | "help" => Ok(Command::Help),
            "-V" | "--version" | "version" => Ok(Command::Version),
            other => Err(ArgError::Unknown(other.to_string())),
        },
        _ => Err(ArgError::TooMany),
    }
}

/// Parses what follows `pult hooks`.
fn parse_hooks(args: &[String]) -> Result<Hooks, ArgError> {
    let [sub, rest @ ..] = args else {
        return Err(ArgError::Missing(HOOKS_SUBCOMMANDS));
    };
    let action = match sub.as_str() {
        "status" => return no_more(rest).map(|()| Hooks::Status),
        "install" => Action::Install,
        "uninstall" => Action::Uninstall,
        other => return Err(ArgError::Unknown(other.to_string())),
    };
    let yes = optional_flag(rest, "--yes")?;
    Ok(Hooks::Change { action, yes })
}

const HOOKS_SUBCOMMANDS: &str = "sub-command: status, install or uninstall";

const ATTACH_TARGET: &str = "session: a Pult session number or a session id";

/// Whether `rest` is the flag `name` alone (`true`) or nothing (`false`).
fn optional_flag(rest: &[String], name: &str) -> Result<bool, ArgError> {
    match rest {
        [flag] if flag == name => Ok(true),
        _ => no_more(rest).map(|()| false),
    }
}

/// Accepts no further arguments.
fn no_more(rest: &[String]) -> Result<(), ArgError> {
    match rest {
        [] => Ok(()),
        [other] => Err(ArgError::Unknown(other.to_string())),
        _ => Err(ArgError::TooMany),
    }
}

/// Explains `error` on `err` and returns [`EXIT_USAGE`].
pub fn usage_error(error: &ArgError, err: &mut dyn Write) -> ExitCode {
    // If stderr is gone there is nobody to tell.
    let _ = writeln!(err, "pult: {error}\nTry 'pult --help'.");
    ExitCode::from(EXIT_USAGE)
}

/// Success when the output was written, failure otherwise (a closed pipe, a full disk).
pub fn written(result: io::Result<()>) -> ExitCode {
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(_) => ExitCode::FAILURE,
    }
}

#[cfg(test)]
mod tests;
