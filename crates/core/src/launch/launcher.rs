//! Carries out an open request, in the order that keeps the rule "never a second copy":
//!
//! 1. A fresh snapshot and [`open_action`] must say [`OpenAction::Start`].
//! 2. Startup-window guard: a `claude` started a moment ago is not in the registry yet. Every
//!    owned session started to resume a conversation carries its id in [`RESUME_OPTION`]; if
//!    one carries this id and no live row shows that its pane moved on to another
//!    conversation, it is attached to instead of starting again (`guard`).
//! 3. A second fresh snapshot must still say `Start` ([`recheck`]).
//! 4. The folder must exist; the command is an argument vector, never a shell string
//!    (`create`).
//!
//! Only new owned sessions (`pult-<n>` plus the owned option) are ever created; no tmux
//! session is killed, renamed or changed here.
//!
//! [`RESUME_OPTION`]: crate::tmux::RESUME_OPTION

use std::path::Path;

use super::argv::{new_session_argv, start_argv};
use super::decision::{OpenAction, open_action, recheck};
use super::guard::just_started;
use super::locate::DEFAULT_PROGRAM;
use super::opened::{NOT_LISTED, Opened, attach, cannot_list, unknown};
use crate::processes::ProcessTable;
use crate::sessions::{Session, Snapshotter};
use crate::tmux::{SessionName, Tmux};

/// Starts or finds the tmux session of a conversation.
#[derive(Debug, Clone)]
pub struct Launcher {
    pub(super) tmux: Tmux,
    /// `None` when no `claude` was found: sessions that run can still be attached to, but
    /// nothing is started.
    pub(super) program: Option<String>,
}

impl Launcher {
    /// A launcher that starts [`DEFAULT_PROGRAM`] on this tmux server.
    pub fn new(tmux: Tmux) -> Self {
        Launcher {
            tmux,
            program: Some(DEFAULT_PROGRAM.to_string()),
        }
    }

    /// The same launcher starting another program (a stand-in in tests). `None` when the
    /// program is empty or starts with `-`, which could be read as an option.
    pub fn with_program(self, program: &str) -> Option<Self> {
        if program.is_empty() || program.starts_with('-') {
            return None;
        }
        Some(Launcher {
            program: Some(program.to_string()),
            ..self
        })
    }

    /// A launcher on `tmux` starting the `claude` found at `claude`, or one that starts
    /// nothing (only attaches) when it is `None`, not UTF-8, or refused by
    /// [`Launcher::with_program`].
    pub fn for_claude(tmux: Tmux, claude: Option<&Path>) -> Self {
        let base = Launcher::new(tmux);
        claude
            .and_then(Path::to_str)
            .and_then(|program| base.clone().with_program(program))
            .unwrap_or_else(|| base.without_program())
    }

    /// The same launcher with no program to start: every start answers
    /// [`CLAUDE_NOT_FOUND`](super::CLAUDE_NOT_FOUND); attaching to running sessions still
    /// works.
    pub fn without_program(self) -> Self {
        Launcher {
            program: None,
            ..self
        }
    }

    /// The program started for a conversation, `None` when there is none.
    pub fn program(&self) -> Option<&str> {
        self.program.as_deref()
    }

    /// Click on a session row.
    pub fn open(
        &self,
        session_id: &str,
        snap: &mut Snapshotter,
        procs: &impl ProcessTable,
    ) -> Opened {
        let rows = snap.snapshot(procs);
        let Some(row) = find(&rows, session_id) else {
            return unknown(NOT_LISTED);
        };
        match open_action(row) {
            OpenAction::Start { session_id, cwd } => {
                self.start(&session_id, &cwd, &rows, snap, procs)
            }
            other => self.settle(&other),
        }
    }

    /// "New session" in a folder, with optional extra `claude` flags.
    pub fn new_session(&self, cwd: &Path, extra: &[String]) -> Opened {
        let argv = new_session_argv(extra).ok_or(
            "These flags would resume an existing conversation; open it from the list instead.",
        );
        self.launch(cwd, argv, None)
    }

    /// Steps 2–4 of the module doc for a row that said `Start`.
    fn start(
        &self,
        id: &str,
        cwd: &Path,
        rows: &[Session],
        snap: &mut Snapshotter,
        procs: &impl ProcessTable,
    ) -> Opened {
        match just_started(&self.tmux, id, rows) {
            Ok(Some(session)) => return attach(session, false),
            Ok(None) => {}
            Err(err) => return cannot_list(&err),
        }
        let before = OpenAction::Start {
            session_id: id.to_string(),
            cwd: cwd.to_path_buf(),
        };
        let fresh = snap.snapshot(procs);
        match recheck(&before, find(&fresh, id)) {
            OpenAction::Start { session_id, cwd } => {
                let argv = start_argv(&session_id).ok_or("Its session id is not a plain id.");
                self.launch(&cwd, argv, Some(&session_id))
            }
            other => self.settle(&other),
        }
    }

    /// Maps a decision that starts nothing.
    pub(super) fn settle(&self, action: &OpenAction) -> Opened {
        match action {
            OpenAction::Attach { tmux_session } => self.attach_existing(tmux_session),
            OpenAction::Elsewhere { reason } => Opened::Elsewhere {
                message: reason.message().to_string(),
            },
            _ => unknown(action.message().unwrap_or_default()),
        }
    }

    /// Attaches only to a session tmux still has.
    fn attach_existing(&self, session: &SessionName) -> Opened {
        match self.tmux.has_session(session) {
            Ok(true) => attach(session.clone(), false),
            Ok(false) => unknown(format!("Its tmux session {session} is gone.")),
            Err(err) => unknown(format!("Cannot check its tmux session: {err}")),
        }
    }
}

fn find<'a>(rows: &'a [Session], id: &str) -> Option<&'a Session> {
    rows.iter().find(|row| row.id == id)
}
