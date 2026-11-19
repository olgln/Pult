//! `pult --help` and `pult --version`.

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
         Usage: pult [OPTION]\n       \
         pult list [--json]\n       \
         pult hooks status | install [--yes] | uninstall [--yes]\n\
         \n\
         Commands:\n  \
         list               Print every session: status, place, project, title, last activity\n  \
         list --json        Print the sessions as JSON\n  \
         hooks status       Show whether Pult's hooks are in Claude Code's settings\n  \
         hooks install      Show the change that adds them; --yes applies it\n  \
         hooks uninstall    Show the change that removes them; --yes applies it\n  \
         hook               Used by Claude Code hooks; not for manual use\n\
         \n\
         Options:\n  \
         -h, --help         Print this help\n  \
         -V, --version      Print the version\n",
        version = pult_core::version()
    )
}

#[cfg(test)]
mod tests;
