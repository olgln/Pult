//! The command line: the [`Command`] it asks for, [`parse_args`], and how a command line
//! that could not be understood is reported (exit code [`EXIT_USAGE`]).

use std::fmt;
use std::io::{self, Write};
use std::process::ExitCode;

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
}

/// A command line that could not be understood.
#[derive(Debug, PartialEq, Eq)]
pub enum ArgError {
    Unknown(String),
    TooMany,
}

impl fmt::Display for ArgError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ArgError::Unknown(arg) => write!(f, "unknown argument '{arg}'"),
            ArgError::TooMany => write!(f, "too many arguments"),
        }
    }
}

/// Parses the arguments that follow the program name.
pub fn parse_args(args: &[String]) -> Result<Command, ArgError> {
    match args {
        [] => Ok(Command::Help),
        [first, rest @ ..] if first == "list" => match rest {
            [] => Ok(Command::List { json: false }),
            [flag] if flag == "--json" => Ok(Command::List { json: true }),
            [other] => Err(ArgError::Unknown(other.to_string())),
            _ => Err(ArgError::TooMany),
        },
        [arg] => match arg.as_str() {
            "-h" | "--help" | "help" => Ok(Command::Help),
            "-V" | "--version" | "version" => Ok(Command::Version),
            other => Err(ArgError::Unknown(other.to_string())),
        },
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
