//! `pult --help` (every command, the picker's keys) and `pult --version`.

use std::io::{self, Write};

/// Writes the help text.
pub fn write_help(out: &mut dyn Write) -> io::Result<()> {
    out.write_all(help_text().as_bytes())
}

/// Writes `pult <version>`.
pub fn write_version(out: &mut dyn Write) -> io::Result<()> {
    writeln!(out, "pult {}", pult_core::version())
}

fn help_text() -> String {
    format!(
        "pult {version}\n\
         Control panel for Claude Code sessions.\n\
         \n\
         Usage: pult [pick]\n       \
         pult list [--json]\n       \
         pult attach <number | id>\n       \
         pult new [-- <claude flags>...]\n       \
         pult hooks status | install [--yes] | uninstall [--yes]\n       \
         pult hook\n\
         \n\
         Commands:\n  \
         pick               Choose a session, or a new one here, from a list (also: pult)\n  \
         list               Print every session: status, place, project, title, last activity\n  \
         list --json        Print the sessions as JSON\n  \
         attach <target>    Open a session in this terminal: a Pult session number (3 for\n                     \
         pult-3) or a session id or its prefix; never starts a second copy\n  \
         new [-- flags]     Start a new conversation in this folder; flags go to claude\n  \
         hooks status       Show whether Pult's hooks are in Claude Code's settings\n  \
         hooks install      Show the change that adds them; --yes applies it\n  \
         hooks uninstall    Show the change that removes them; --yes applies it\n  \
         hook               Used by Claude Code hooks; not for manual use\n\
         \n\
         Picker keys: arrows, Ctrl-P/Ctrl-N, PgUp/PgDn, Home/End move; type to filter,\n\
         Backspace deletes; Enter opens; Esc clears the filter, then quits; Ctrl-C quits.\n\
         Inside tmux, pult switches the current client to the session instead of nesting\n\
         tmux.\n\
         \n\
         Options:\n  \
         -h, --help         Print this help\n  \
         -V, --version      Print the version\n",
        version = pult_core::version()
    )
}

#[cfg(test)]
mod tests;
