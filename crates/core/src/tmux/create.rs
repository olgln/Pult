//! Creating owned sessions: the `new-session` call that sets the owned options in the same
//! tmux call, the resume tags those sessions may carry, and the argvs that attach a terminal
//! or switch a tmux client to one.

use std::path::Path;

use super::{OWNED_OPTION, OWNED_PREFIX, RESUME_OPTION, SessionName, Tmux, TmuxError};

/// An owned session tagged with [`RESUME_OPTION`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResumeTag {
    pub session: SessionName,
    /// The conversation id the session was started to resume.
    pub session_id: String,
}

/// The format of [`Tmux::resume_tags`]: name, owned option, resume option, tab-separated.
pub const RESUME_FORMAT: &str = "#{session_name}\t#{@pult_owned}\t#{@pult_resume}";

/// Parses `list-sessions -F RESUME_FORMAT` output. Only owned sessions (prefix and option)
/// with a safe name and a non-empty resume id are kept; other lines are skipped.
pub fn parse_resume_tags(output: &str) -> Vec<ResumeTag> {
    output
        .lines()
        .filter_map(|line| {
            let [name, owned, id] = line.split('\t').collect::<Vec<_>>()[..] else {
                return None;
            };
            if owned != "1" || !name.starts_with(OWNED_PREFIX) || id.is_empty() {
                return None;
            }
            Some(ResumeTag {
                session: SessionName::new(name).ok()?,
                session_id: id.to_string(),
            })
        })
        .collect()
}

impl Tmux {
    /// The owned sessions tagged with [`RESUME_OPTION`]; empty when no server is running.
    pub fn resume_tags(&self) -> Result<Vec<ResumeTag>, TmuxError> {
        self.list(RESUME_FORMAT).map(|out| parse_resume_tags(&out))
    }

    /// The arguments that create an owned session, detached, in `cwd`, and set its options
    /// in the same tmux call (so it is never visible without the owned flag).
    ///
    /// An empty `command` runs the user's default shell. Note tmux's rule: a command of
    /// exactly one word is run through `sh -c`; two or more words are executed directly.
    pub fn create_args(
        name: &SessionName,
        cwd: &Path,
        command: &[String],
    ) -> Result<Vec<String>, TmuxError> {
        Self::create_args_with_resume(name, cwd, command, None)
    }

    /// [`Tmux::create_args`], also setting [`RESUME_OPTION`] to `resume_id` when given, in
    /// the same tmux call.
    pub fn create_args_with_resume(
        name: &SessionName,
        cwd: &Path,
        command: &[String],
        resume_id: Option<&str>,
    ) -> Result<Vec<String>, TmuxError> {
        let cwd = cwd
            .to_str()
            .ok_or_else(|| TmuxError::InvalidPath(cwd.to_path_buf()))?;
        let mut args: Vec<String> = ["new-session", "-d", "-s", name.as_str(), "-c", cwd]
            .map(String::from)
            .to_vec();
        args.extend(command.iter().cloned());
        for option in owned_options(&name.window_target(), resume_id) {
            args.push(";".to_string());
            args.extend(option);
        }
        Ok(args)
    }

    /// Creates an owned session (see [`Tmux::create_args`]).
    pub fn create_owned_session(
        &self,
        name: &SessionName,
        cwd: &Path,
        command: &[String],
    ) -> Result<(), TmuxError> {
        self.create_owned_session_with_resume(name, cwd, command, None)
    }

    /// Creates an owned session, tagged with `resume_id` when given (see
    /// [`Tmux::create_args_with_resume`]).
    pub fn create_owned_session_with_resume(
        &self,
        name: &SessionName,
        cwd: &Path,
        command: &[String],
        resume_id: Option<&str>,
    ) -> Result<(), TmuxError> {
        let args = Self::create_args_with_resume(name, cwd, command, resume_id)?;
        let args: Vec<&str> = args.iter().map(String::as_str).collect();
        self.run_ok(&args).map(drop)
    }

    /// The argument vector that attaches a terminal to the session, program first. `-u`
    /// keeps UTF-8 output even when the app was started without a UTF-8 locale.
    pub fn attach_argv(&self, name: &SessionName) -> Vec<String> {
        self.argv(&["-u", "attach-session", "-t", &name.target()])
    }

    /// The argument vector that switches the current tmux client to the session, program
    /// first: what `pult attach` runs from inside tmux instead of nesting an attach.
    pub fn switch_argv(&self, name: &SessionName) -> Vec<String> {
        self.argv(&["switch-client", "-t", &name.target()])
    }
}

/// The `set-option` commands of an owned session's window, in order: the owned flag, the
/// resume tag when given, no status line, and the size of the latest client.
fn owned_options(window: &str, resume_id: Option<&str>) -> Vec<Vec<String>> {
    let words = |list: &[&str]| list.iter().map(|w| w.to_string()).collect::<Vec<_>>();
    let owned = Some(words(&["set-option", "-t", window, OWNED_OPTION, "1"]));
    let resume = resume_id.map(|id| words(&["set-option", "-t", window, RESUME_OPTION, id]));
    let status = Some(words(&["set-option", "-t", window, "status", "off"]));
    let size = Some(words(&[
        "set-option",
        "-w",
        "-t",
        window,
        "window-size",
        "latest",
    ]));
    [owned, resume, status, size]
        .into_iter()
        .flatten()
        .collect()
}
