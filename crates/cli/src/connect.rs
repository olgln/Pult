//! Acting on the answer of an open request ([`Opened`]): attach this terminal to the tmux
//! session, switch the current tmux client to it, or explain why there is nothing to
//! connect to. Every command that opens a session ends here, through [`connect`].
//!
//! [`plan`] decides, purely; [`carry_out`] runs the one tmux command, with the terminal
//! inherited, and waits for it.

use std::io::Write;
use std::process::{Command, ExitCode};

use pult_core::launch::Opened;
use pult_core::tmux::{NESTING_VARS, Tmux};

/// What `pult` does with an [`Opened`] answer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Plan {
    /// Outside tmux: attach this terminal to the session and wait until it detaches.
    Attach(Vec<String>),
    /// Inside tmux: switch the current client to the session instead of nesting one.
    Switch(Vec<String>),
    /// Nothing to connect to: print `pult: <message>` and fail.
    Refuse(String),
}

/// Connects this terminal to the session `opened` names on `tmux`; the exit code is tmux's
/// success or failure, or failure when there is no session to connect to.
pub fn connect(opened: &Opened, tmux: &Tmux, inside_tmux: bool, err: &mut dyn Write) -> ExitCode {
    carry_out(&plan(opened, inside_tmux, tmux), err)
}

/// The plan for `opened`: attach or switch to its session, or refuse with its message.
pub fn plan(opened: &Opened, inside_tmux: bool, tmux: &Tmux) -> Plan {
    match opened {
        Opened::Attach { tmux_session, .. } if inside_tmux => {
            Plan::Switch(tmux.switch_argv(tmux_session))
        }
        Opened::Attach { tmux_session, .. } => Plan::Attach(tmux.attach_argv(tmux_session)),
        Opened::Elsewhere { message } | Opened::Unknown { message } => {
            Plan::Refuse(message.clone())
        }
    }
}

/// Carries out `plan` and returns the exit code.
pub fn carry_out(plan: &Plan, err: &mut dyn Write) -> ExitCode {
    match plan {
        Plan::Attach(argv) => run_tmux(argv, true, err),
        // `switch-client` finds the client to switch through `$TMUX` and `$TMUX_PANE`.
        Plan::Switch(argv) => run_tmux(argv, false, err),
        Plan::Refuse(message) => refuse(message, err),
    }
}

/// Prints `pult: <message>` on `err` and returns failure.
pub fn refuse(message: &str, err: &mut dyn Write) -> ExitCode {
    // If stderr is gone there is nobody to tell.
    let _ = writeln!(err, "pult: {message}");
    ExitCode::FAILURE
}

/// Runs `argv` (program first, never through a shell) with this process's terminal and
/// waits; `clear_nesting` removes [`NESTING_VARS`] so tmux does not refuse to nest.
fn run_tmux(argv: &[String], clear_nesting: bool, err: &mut dyn Write) -> ExitCode {
    let mut command = Command::new(&argv[0]);
    command.args(&argv[1..]);
    if clear_nesting {
        for var in NESTING_VARS {
            command.env_remove(var);
        }
    }
    match command.status() {
        Ok(status) if status.success() => ExitCode::SUCCESS,
        Ok(_) => ExitCode::FAILURE,
        Err(e) => refuse(&format!("could not run tmux: {e}"), err),
    }
}

#[cfg(test)]
mod tests;
