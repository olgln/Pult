//! The dependencies every command gets injected: `main` fills them from the real
//! environment, tests from a fake home and a fake process table.

use std::path::PathBuf;

use pult_core::processes::ProcessTable;
use pult_core::tmux::Tmux;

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
}
