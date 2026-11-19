//! The dependencies every command gets injected: `main` fills them from the real
//! environment, tests from a fake home and a fake process table. The `require_*` helpers
//! report a missing one the same way in every command.

use std::io::Write;
use std::path::{Path, PathBuf};

use pult_core::launch::Launcher;
use pult_core::processes::ProcessTable;
use pult_core::tmux::Tmux;

/// Shown when tmux is not installed.
pub const TMUX_NOT_FOUND: &str = "tmux not found. Install it: brew install tmux";

/// Shown when the current folder cannot be read.
pub const CWD_UNREADABLE: &str = "Cannot read the current folder.";

/// What the commands need from the outside world.
pub struct Context<P: ProcessTable> {
    /// The home folder; `None` when `$HOME` is not set.
    pub home: Option<PathBuf>,
    /// `None` when tmux is not installed.
    pub tmux: Option<Tmux>,
    pub procs: P,
    /// Milliseconds since the Unix epoch when the command started.
    pub now_ms: u64,
    /// The local time zone's offset east of UTC, in seconds. A function, so only the
    /// commands that need it pay for asking.
    pub utc_offset: fn() -> i64,
    /// The pid of the process that started this one.
    pub parent_pid: Option<u32>,
    /// `$TMUX_PANE` when set and not empty.
    pub tmux_pane: Option<String>,
    /// The running program; `None` when it cannot be found.
    pub exe: Option<PathBuf>,
    /// The current folder; `None` when it cannot be read.
    pub cwd: Option<PathBuf>,
    /// Whether `pult` runs inside tmux (`$TMUX` set and not empty).
    pub inside_tmux: bool,
    /// The `claude` program to start; `None` when none was found.
    pub claude: Option<PathBuf>,
    /// The `stty` program the picker drives the terminal with (`/bin/stty` from `main`, a
    /// stand-in in tests). `None`: the picker runs over plain streams at a fixed size.
    pub stty: Option<PathBuf>,
}

impl<P: ProcessTable> Context<P> {
    /// The home folder, or `None` after saying on `err` that `HOME` is not set.
    pub fn require_home(&self, err: &mut dyn Write) -> Option<&Path> {
        if self.home.is_none() {
            let _ = writeln!(err, "pult: HOME is not set");
        }
        self.home.as_deref()
    }

    /// The tmux handle, or `None` after saying on `err` that tmux is not installed.
    pub fn require_tmux(&self, err: &mut dyn Write) -> Option<&Tmux> {
        if self.tmux.is_none() {
            let _ = writeln!(err, "pult: {TMUX_NOT_FOUND}");
        }
        self.tmux.as_ref()
    }

    /// The current folder, or `None` after saying on `err` that it cannot be read.
    pub fn require_cwd(&self, err: &mut dyn Write) -> Option<&Path> {
        if self.cwd.is_none() {
            let _ = writeln!(err, "pult: {CWD_UNREADABLE}");
        }
        self.cwd.as_deref()
    }

    /// A launcher on `tmux` starting [`Context::claude`], or one that starts nothing (only
    /// attaches) when no usable `claude` was found.
    pub fn launcher(&self, tmux: &Tmux) -> Launcher {
        let base = Launcher::new(tmux.clone());
        self.claude
            .as_deref()
            .and_then(Path::to_str)
            .and_then(|program| base.clone().with_program(program))
            .unwrap_or_else(|| base.without_program())
    }
}

#[cfg(test)]
mod tests;
