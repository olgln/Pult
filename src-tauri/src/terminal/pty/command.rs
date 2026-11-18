//! What to run in a PTY: an argument vector, a folder and environment changes, turned into
//! portable-pty's command. Never a shell string.

use std::path::PathBuf;

use portable_pty::CommandBuilder;

use super::PtyError;

/// What to run in the PTY.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Spawn {
    /// Program first, then its arguments. Never a shell string.
    pub argv: Vec<String>,
    pub cwd: Option<PathBuf>,
    /// Set on top of the app's environment.
    pub env: Vec<(String, String)>,
    /// Removed from the app's environment.
    pub env_remove: Vec<String>,
}

impl Spawn {
    /// The command to start; [`PtyError::EmptyCommand`] without a program.
    pub(super) fn command(&self) -> Result<CommandBuilder, PtyError> {
        let (program, args) = self.argv.split_first().ok_or(PtyError::EmptyCommand)?;
        let mut cmd = CommandBuilder::new(program);
        cmd.args(args);
        if let Some(cwd) = &self.cwd {
            cmd.cwd(cwd);
        }
        for (key, value) in &self.env {
            cmd.env(key, value);
        }
        for key in &self.env_remove {
            cmd.env_remove(key);
        }
        Ok(cmd)
    }
}
