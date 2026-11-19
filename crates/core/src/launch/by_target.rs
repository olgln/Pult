//! Opening what `pult attach <target>` names. An owned number is only attached to, never
//! started; a conversation goes through [`Launcher::open`] with all its safety steps.

use super::launcher::Launcher;
use super::opened::{Opened, attach, unknown};
use super::target::{AttachTarget, resolve_conversation};
use crate::processes::ProcessTable;
use crate::sessions::Snapshotter;
use crate::tmux::SessionName;

impl Launcher {
    /// `pult attach <target>`: attach to an owned session, or open a conversation.
    pub fn open_target(
        &self,
        target: &AttachTarget,
        snap: &mut Snapshotter,
        procs: &impl ProcessTable,
    ) -> Opened {
        match target {
            AttachTarget::Owned(name) => self.attach_owned(name),
            AttachTarget::Conversation(prefix) => {
                let rows = snap.snapshot(procs);
                match resolve_conversation(prefix, &rows) {
                    Ok(row) => self.open(&row.id, snap, procs),
                    Err(err) => unknown(err.to_string()),
                }
            }
        }
    }

    /// Attaches only to a session tmux has and Pult owns (prefix and owned option).
    fn attach_owned(&self, name: &SessionName) -> Opened {
        let sessions = match self.tmux.list_sessions() {
            Ok(sessions) => sessions,
            Err(err) => return unknown(format!("Cannot list the tmux sessions: {err}")),
        };
        match sessions.iter().find(|s| s.name == name.as_str()) {
            Some(info) if info.is_owned() => attach(name.clone(), false),
            Some(_) => unknown(format!("The tmux session {name} was not started by Pult.")),
            None => unknown(format!("There is no Pult session {name}.")),
        }
    }
}
