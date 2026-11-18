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
}
