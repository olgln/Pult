//! The live-process side: Claude Code's registry of running processes and whether each
//! entry's process is really still alive. [`registry`] reads the `<pid>.json` files;
//! [`liveness`] checks a pid and its start time against the process table; [`ancestry`]
//! follows a pid's parents.

pub mod ancestry;
pub mod liveness;
pub mod registry;

pub use ancestry::{MAX_ANCESTOR_STEPS, ancestors};
pub use liveness::{
    Liveness, ProcessStart, ProcessTable, START_TOLERANCE_SECS, StartTime, SystemProcesses,
    is_alive,
};
pub use registry::{Kind, RegistryEntry, TmuxLocation, read_dir};
