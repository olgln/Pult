//! The tmux server the terminal pane attaches to, and the PTY command and environment of a
//! `tmux attach` client.
//!
//! A terminal may attach to any tmux session that exists, owned by Pult or not; attaching
//! never changes the session.

use std::ffi::OsStr;
use std::path::PathBuf;

use pult_core::tmux::{NESTING_VARS, SessionName, Tmux};

use super::pty::Spawn;

/// `TERM` of the attach client: xterm.js speaks xterm.
pub const TERM: &str = "xterm-256color";
/// Used for `LANG` when the app has no UTF-8 locale (an app started from Finder has none).
pub const FALLBACK_LANG: &str = "en_US.UTF-8";

/// The tmux server and the folder attach clients start in; held in Tauri state.
#[derive(Debug, Clone)]
pub struct Attach {
    pub tmux: Tmux,
    pub home: PathBuf,
}

impl Attach {
    /// The default server of the tmux found in `path_var`; a bare `tmux` (spawning it then
    /// reports the error) when none is found, `/` when there is no home folder.
    pub fn new(path_var: Option<&OsStr>, home: Option<PathBuf>) -> Self {
        let program = pult_core::tmux::locate(path_var).unwrap_or_else(|| PathBuf::from("tmux"));
        Attach {
            tmux: Tmux::new(program),
            home: home.unwrap_or_else(|| PathBuf::from("/")),
        }
    }

    /// Checks the name and that tmux has the session, and returns the PTY command that
    /// attaches to it. Errors are messages for the UI.
    pub fn spawn_spec(&self, tmux_session: &str) -> Result<Spawn, String> {
        let name = SessionName::new(tmux_session).map_err(|e| e.to_string())?;
        match self.tmux.has_session(&name) {
            Ok(true) => {}
            Ok(false) => return Err(format!("The tmux session {name} does not exist.")),
            Err(e) => return Err(e.to_string()),
        }
        Ok(Spawn {
            argv: self.tmux.attach_argv(&name),
            cwd: Some(self.home.clone()),
            env: client_env(std::env::var("LANG").ok().as_deref()),
            env_remove: NESTING_VARS.iter().map(|v| v.to_string()).collect(),
        })
    }
}

/// Environment of the attach client: the terminal type, true colour, and a UTF-8 `LANG`.
pub fn client_env(lang: Option<&str>) -> Vec<(String, String)> {
    let utf8 = |l: &&str| {
        let l = l.to_ascii_lowercase();
        l.contains("utf-8") || l.contains("utf8")
    };
    let lang = lang.filter(utf8).unwrap_or(FALLBACK_LANG);
    vec![
        ("TERM".into(), TERM.into()),
        ("COLORTERM".into(), "truecolor".into()),
        ("LANG".into(), lang.into()),
    ]
}
