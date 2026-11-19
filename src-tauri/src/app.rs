//! The window's shared state, built from the environment: the tmux server and home folder
//! for terminals, the launcher with the `claude` it found, and the session feed. Tauri
//! keeps these (with the table of open terminals and the preferences file) for the invoke
//! commands.

use std::ffi::OsStr;
use std::path::{Path, PathBuf};

use pult_core::launch::{Launcher, locate_claude};
use pult_core::log::log;
use pult_core::prefs::prefs_file;
use pult_core::sessions::Paths;
use pult_core::tmux::Tmux;
use tauri::{Builder, Runtime};

use crate::sessions::SessionFeed;
use crate::terminal::{Attach, Terminals};

/// What the invoke commands find in Tauri state.
pub struct AppState {
    pub attach: Attach,
    pub launcher: Launcher,
    pub feed: SessionFeed,
}

impl AppState {
    /// The state for the tmux and `claude` found in `path_var` (and, for `claude`, the usual
    /// folders under `home`). Nothing is read or started yet.
    pub fn new(path_var: Option<&OsStr>, home: PathBuf) -> Self {
        let tmux = pult_core::tmux::locate(path_var).map(Tmux::new);
        let feed = SessionFeed::new(Paths::from_home(&home), tmux);
        let attach = Attach::new(path_var, Some(home));
        let claude = locate_claude(path_var, &attach.home);
        let launcher = launcher_for(attach.tmux.clone(), claude.as_deref());
        AppState {
            attach,
            launcher,
            feed,
        }
    }

    /// Hands the state to Tauri, with an empty table of open terminals and the preferences
    /// file under the home folder.
    pub fn manage<R: Runtime>(self, builder: Builder<R>) -> Builder<R> {
        builder
            .manage(PrefsFile(prefs_file(&self.attach.home)))
            .manage(self.attach)
            .manage(self.launcher)
            .manage(Terminals::default())
            .manage(self.feed)
    }
}

/// Where Pult's own preferences live (`<home>/.pult/prefs.json`), for the settings commands.
pub struct PrefsFile(pub PathBuf);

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

#[cfg(test)]
mod tests;
