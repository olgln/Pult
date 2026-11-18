//! The tmux server the terminal pane attaches to, the PTY environment of a `tmux attach`
//! client, and the [`Launcher`] that starts sessions on the same server.
//!
//! A terminal may attach to any tmux session that exists, owned by Pult or not; attaching
//! never changes the session.

use std::ffi::OsStr;
use std::path::{Path, PathBuf};

use pult_core::launcher::{Launcher, locate_claude};
use pult_core::log::log;
use pult_core::tmux::{NESTING_VARS, SessionName, Tmux};

use crate::pty::Spawn;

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
    pub fn new(path_var: Option<&std::ffi::OsStr>, home: Option<PathBuf>) -> Self {
        let program = pult_core::tmux::locate(path_var).unwrap_or_else(|| PathBuf::from("tmux"));
        Attach {
            tmux: Tmux::new(program),
            home: home.unwrap_or_else(|| PathBuf::from("/")),
        }
    }

    /// The launcher for this server, starting the `claude` found in `path_var` or the usual
    /// folders under the home folder; without one it starts nothing.
    pub fn launcher(&self, path_var: Option<&OsStr>) -> Launcher {
        launcher_for(
            self.tmux.clone(),
            locate_claude(path_var, &self.home).as_deref(),
        )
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

/// A launcher on `tmux` starting `claude`, or one that starts nothing when `claude` is
/// `None` or not a usable program path.
pub fn launcher_for(tmux: Tmux, claude: Option<&Path>) -> Launcher {
    let base = Launcher::new(tmux);
    let found = claude
        .and_then(Path::to_str)
        .and_then(|program| base.clone().with_program(program));
    match found {
        Some(launcher) => {
            log(format!(
                "claude: {}",
                launcher.program().unwrap_or_default()
            ));
            launcher
        }
        None => {
            log("claude: not found; running sessions can be attached, none started");
            base.without_program()
        }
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
    use pult_core::testing::PrivateServer;
    use pult_core::tmux::TmuxError;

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
    fn new_finds_tmux_and_home_of_this_environment() {
        let attach = Attach::new(std::env::var_os("PATH").as_deref(), std::env::home_dir());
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
    fn spawn_spec_attaches_to_an_existing_session_only() {
        let server = PrivateServer::start();
        let attach = Attach {
            tmux: server.tmux().clone(),
            home: server.dir().to_path_buf(),
        };
        assert_eq!(
            attach.spawn_spec("work").unwrap_err(),
            "The tmux session work does not exist."
        );
        // Any session may be attached to, not only Pult's own.
        server.query(&["new-session", "-d", "-s", "work", "/bin/sleep", "600"]);
        let spec = attach.spawn_spec("work").unwrap();
        assert_eq!(
            spec.argv,
            server
                .tmux()
                .attach_argv(&SessionName::new("work").unwrap())
        );
        assert!(
            spec.argv
                .ends_with(&["-t".to_string(), "=work".to_string()])
        );
        assert_eq!(spec.cwd.as_deref(), Some(server.dir()));
        assert_eq!(spec.env_remove, ["TMUX", "TMUX_PANE"]);
        // Attaching created and changed nothing.
        let sessions = server.tmux().list_sessions().unwrap();
        assert_eq!(sessions.len(), 1);
        assert!(!sessions[0].is_owned());
    }

    #[test]
    fn spawn_spec_refuses_bad_names_and_reports_tmux_errors() {
        let attach = Attach {
            tmux: Tmux::new("/nonexistent/tmux"),
            home: PathBuf::from("/"),
        };
        for bad in ["", "a:b", "=x", "-t", "a b"] {
            assert_eq!(
                attach.spawn_spec(bad).unwrap_err(),
                TmuxError::InvalidName(bad.into()).to_string()
            );
        }
        let error = attach.spawn_spec("pult-1").unwrap_err();
        assert!(error.starts_with("could not run tmux"), "{error}");
    }

    #[test]
    fn the_launcher_uses_the_claude_it_finds_or_starts_nothing() {
        let tmux = Tmux::new("/nonexistent/tmux");
        let found = launcher_for(tmux.clone(), Some(Path::new("/opt/x/claude")));
        assert_eq!(found.program(), Some("/opt/x/claude"));
        assert_eq!(launcher_for(tmux.clone(), None).program(), None);
        // A path that reads as an option is never started.
        assert_eq!(launcher_for(tmux, Some(Path::new("-c"))).program(), None);

        let attach = Attach {
            tmux: Tmux::new("/nonexistent/tmux"),
            home: PathBuf::from("/nonexistent-home"),
        };
        let empty = std::ffi::OsString::new();
        let program = attach.launcher(Some(&empty)).program().map(PathBuf::from);
        assert!(
            program.as_deref().is_none_or(Path::is_absolute),
            "{program:?}"
        );
    }
}
