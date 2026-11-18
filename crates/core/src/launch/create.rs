//! Creating the new owned tmux session for a start: the folder check, the command (an
//! argument vector, never a shell string) and the next free `pult-<n>` name, retried when a
//! name is taken between listing and creating.

use std::path::Path;

use super::launcher::Launcher;
use super::opened::{CLAUDE_NOT_FOUND, Opened, attach, unknown};
use crate::log::log;
use crate::tmux::{SessionInfo, SessionName, TmuxError, next_owned_name};

/// How many `pult-<n>` names are tried when a name is taken between listing and creating.
const NAME_ATTEMPTS: usize = 3;

/// The script that runs a lone program when tmux would otherwise hand a one-word command to
/// the user's shell: the program arrives as `$0`, so its path is data, never parsed.
const EXEC_LONE_PROGRAM: &str = "exec \"$0\"";

impl Launcher {
    /// Checks the folder and the command, then creates a new owned session.
    pub(super) fn launch(
        &self,
        cwd: &Path,
        argv: Result<Vec<String>, &str>,
        resume_id: Option<&str>,
    ) -> Opened {
        if !cwd.is_absolute() || !cwd.is_dir() {
            return unknown(format!(
                "The project folder {} does not exist.",
                cwd.display()
            ));
        }
        let argv = match argv {
            Ok(argv) => argv,
            Err(why) => return unknown(why),
        };
        let Some(command) = self.command(argv) else {
            return unknown(CLAUDE_NOT_FOUND);
        };
        match self.tmux.list_sessions() {
            Ok(existing) => self.create(&existing, cwd, &command, resume_id),
            Err(err) => unknown(format!("Cannot list the tmux sessions: {err}")),
        }
    }

    /// Creates the session under the next free name, trying the next one when tmux says a
    /// name was taken since `existing` was listed.
    pub(super) fn create(
        &self,
        existing: &[SessionInfo],
        cwd: &Path,
        command: &[String],
        resume_id: Option<&str>,
    ) -> Opened {
        let mut taken = existing.to_vec();
        for _ in 0..NAME_ATTEMPTS {
            let name = next_owned_name(&taken);
            let created = self
                .tmux
                .create_owned_session_with_resume(&name, cwd, command, resume_id);
            match created {
                Ok(()) => {
                    log_start(&name, resume_id);
                    return attach(name, true);
                }
                Err(err) if is_duplicate(&err) => taken.push(SessionInfo {
                    name: name.to_string(),
                    attached: 0,
                    owned_option: false,
                }),
                Err(err) => return unknown(format!("Cannot start the tmux session: {err}")),
            }
        }
        unknown("No free tmux session name was found; try again.")
    }

    /// The tmux command for `argv` with the configured program as `argv[0]`. tmux runs a
    /// one-word command through its default shell, which would parse the program path, so a
    /// lone program becomes `/bin/sh -c 'exec "$0"' <program>`; longer commands are
    /// executed directly. `None` without a program.
    pub(super) fn command(&self, argv: Vec<String>) -> Option<Vec<String>> {
        let program = self.program.as_deref()?;
        let mut words = vec![program.to_string()];
        words.extend(argv.into_iter().skip(1));
        if words.len() > 1 {
            return Some(words);
        }
        Some(
            ["/bin/sh", "-c", EXEC_LONE_PROGRAM, program]
                .map(String::from)
                .to_vec(),
        )
    }
}

fn is_duplicate(err: &TmuxError) -> bool {
    matches!(err, TmuxError::Failed { stderr, .. } if stderr.contains("duplicate session"))
}

fn log_start(name: &SessionName, resume_id: Option<&str>) {
    match resume_id {
        Some(id) => log(format!(
            "started tmux session {name} resuming conversation {id}"
        )),
        None => log(format!(
            "started tmux session {name} for a new conversation"
        )),
    }
}
