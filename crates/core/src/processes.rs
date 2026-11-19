//! The live-process side: Claude Code's registry of running processes and whether each
//! entry's process is really still alive. [`registry`] reads the `<pid>.json` files;
//! [`liveness`] checks a pid and its start time against the process table; [`ancestry`]
//! follows a pid's parents.

pub mod ancestry;
pub mod liveness;
pub mod registry;

pub use ancestry::ancestors;
pub use liveness::{Liveness, ProcessStart, ProcessTable, StartTime, SystemProcesses, is_alive};
pub use registry::{ProcessKind, RegistryEntry, TmuxLocation, is_entry_name, read_dir};
