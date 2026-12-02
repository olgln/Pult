//! Listing a server's sessions: the `list-sessions` format and its parser, which sessions
//! Pult owns, the next free owned name, and whether a session exists.

use super::{OWNED_PREFIX, SessionName, Tmux, TmuxError};

/// One line of `list-sessions`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SessionInfo {
    pub name: String,
    /// Number of attached clients.
    pub attached: u32,
    /// Whether [`OWNED_OPTION`](super::OWNED_OPTION) is set to `1`.
    pub owned_option: bool,
}

impl SessionInfo {
    /// Pult manages (may kill) only sessions with both the prefix and the option.
    pub fn is_owned(&self) -> bool {
        self.owned_option && self.name.starts_with(OWNED_PREFIX)
    }
}

/// The `list-sessions` format: name, attached clients, owned option, tab-separated.
pub(super) const LIST_FORMAT: &str = "#{session_name}\t#{session_attached}\t#{@pult_owned}";

/// Parses `list-sessions -F LIST_FORMAT` output. Lines that do not fit are skipped.
pub(super) fn parse_sessions(output: &str) -> Vec<SessionInfo> {
    output
        .lines()
        .filter_map(|line| {
            let mut fields = line.split('\t');
            let name = fields.next().filter(|n| !n.is_empty())?;
            let attached = fields.next()?.parse().ok()?;
            let owned_option = fields.next()? == "1";
            fields.next().is_none().then(|| SessionInfo {
                name: name.to_string(),
                attached,
                owned_option,
            })
        })
        .collect()
}

/// The next free `pult-<n>` name: one more than the highest number in use, from 1.
///
/// Reads the numbers more loosely than [`SessionName::owned_number`]: `u64` parsing also
/// takes a leading `+`, so a session named `pult-+5` counts as 5 here. Kept as it is; a
/// name taken anyway is retried by the launcher.
pub fn next_owned_name(existing: &[SessionInfo]) -> SessionName {
    let highest = existing
        .iter()
        .filter_map(|s| s.name.strip_prefix(OWNED_PREFIX)?.parse::<u64>().ok())
        .max()
        .unwrap_or(0);
    SessionName::owned(highest + 1)
}

/// True when tmux's stderr only says that no server is running (no sessions at all).
pub(super) fn is_no_server(stderr: &str) -> bool {
    stderr.starts_with("no server running") || stderr.starts_with("error connecting to")
}

impl Tmux {
    /// `list-sessions -F format`; empty output when no server is running.
    pub(super) fn list(&self, format: &str) -> Result<String, TmuxError> {
        match self.run_ok(&["list-sessions", "-F", format]) {
            Err(TmuxError::Failed { stderr, .. }) if is_no_server(&stderr) => Ok(String::new()),
            other => other,
        }
    }

    /// Every session of this server; empty when no server is running.
    pub fn list_sessions(&self) -> Result<Vec<SessionInfo>, TmuxError> {
        self.list(LIST_FORMAT).map(|out| parse_sessions(&out))
    }

    /// Whether a session with exactly this name exists.
    pub fn has_session(&self, name: &SessionName) -> Result<bool, TmuxError> {
        let out = self.run(&["has-session", "-t", &name.target()])?;
        Ok(out.status.success())
    }
}
