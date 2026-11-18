//! What the terminal pane attaches to, and the PTY environment of a `tmux attach` client.
//!
//! Step 2: always the development session (`pult_core::dev`), whichever row is selected.
//! Step 4 replaces [`Attach::spawn_spec`]'s target with the selected session.

use std::path::PathBuf;

use pult_core::dev::ensure_dev_session;
use pult_core::tmux::{NESTING_VARS, Tmux, TmuxError};

use crate::pty::Spawn;

/// `TERM` of the attach client: xterm.js speaks xterm.
pub const TERM: &str = "xterm-256color";
/// Used for `LANG` when the app has no UTF-8 locale (an app started from Finder has none).
pub const FALLBACK_LANG: &str = "en_US.UTF-8";

/// The tmux server and the folder new sessions start in; held in Tauri state.
#[derive(Debug, Clone)]
pub struct Attach {
    pub tmux: Tmux,
    pub home: PathBuf,
}

impl Attach {
    /// The user's default tmux server, found in `PATH` or the usual folders.
    pub fn from_environment() -> Self {
        Self::new(std::env::var_os("PATH").as_deref(), std::env::home_dir())
    }

    /// The default server of the tmux found in `path_var`; a bare `tmux` (spawning it then
    /// reports the error) when none is found, `/` when there is no home folder.
    pub fn new(path_var: Option<&std::ffi::OsStr>, home: Option<PathBuf>) -> Self {
        let program = pult_core::tmux::locate(path_var).unwrap_or_else(|| PathBuf::from("tmux"));
        Attach {
            tmux: Tmux::new(program),
            home: home.unwrap_or_else(|| PathBuf::from("/")),
        }
    }

    /// Makes sure the session exists and returns the PTY command that attaches to it.
    pub fn spawn_spec(&self) -> Result<Spawn, TmuxError> {
        let name = ensure_dev_session(&self.tmux, &self.home)?;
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

#[cfg(test)]
mod tests {
    use super::*;
    use pult_core::dev::DEV_SESSION;
    use pult_core::testing::PrivateServer;

    #[test]
    fn client_env_keeps_a_utf8_lang_and_fixes_others() {
        let env = client_env(Some("ru_RU.UTF-8"));
        assert_eq!(
            env,
            [
                ("TERM".to_string(), "xterm-256color".to_string()),
                ("COLORTERM".to_string(), "truecolor".to_string()),
                ("LANG".to_string(), "ru_RU.UTF-8".to_string()),
            ]
        );
        assert_eq!(client_env(Some("en_GB.utf8"))[2].1, "en_GB.utf8");
        assert_eq!(client_env(Some("C"))[2].1, FALLBACK_LANG);
        assert_eq!(client_env(None)[2].1, FALLBACK_LANG);
    }

    #[test]
    fn from_environment_finds_tmux_and_home() {
        let attach = Attach::from_environment();
        assert!(attach.tmux.socket().is_none(), "must be the default server");
        assert!(attach.home.is_absolute());
    }

    #[test]
    fn new_falls_back_without_tmux_or_home() {
        let empty = std::ffi::OsString::new();
        let attach = Attach::new(Some(&empty), None);
        assert_eq!(attach.home, PathBuf::from("/"));
        let program = attach.tmux.program();
        assert!(program == std::path::Path::new("tmux") || program.is_absolute());
    }

    #[test]
    fn spawn_spec_creates_the_dev_session_and_attaches_to_it() {
        let server = PrivateServer::start();
        let attach = Attach {
            tmux: server.tmux().clone(),
            home: server.dir().to_path_buf(),
        };
        let spec = attach.spawn_spec().unwrap();
        let target = format!("={DEV_SESSION}");
        assert_eq!(
            spec.argv,
            server
                .tmux()
                .attach_argv(&pult_core::tmux::SessionName::new(DEV_SESSION).unwrap())
        );
        assert!(spec.argv.ends_with(&["-t".to_string(), target]));
        assert_eq!(spec.cwd.as_deref(), Some(server.dir()));
        assert_eq!(spec.env_remove, ["TMUX", "TMUX_PANE"]);
        let sessions = server.tmux().list_sessions().unwrap();
        assert_eq!(sessions.len(), 1);
        assert_eq!(sessions[0].name, DEV_SESSION);
        assert!(sessions[0].is_owned());
    }

    #[test]
    fn spawn_spec_reports_tmux_errors() {
        let attach = Attach {
            tmux: Tmux::new("/nonexistent/tmux"),
            home: PathBuf::from("/"),
        };
        assert!(matches!(attach.spawn_spec(), Err(TmuxError::Spawn(_))));
    }
}
