//! The session list: what one row says (`model`), how rows are merged from the history
//! index, the process registry, tmux, the hook records, the background jobs, the seen
//! turns and the user's labels ([`resolve()`], pure), the call that reads those sources and
//! merges them ([`Snapshotter`]), the titles and archive the user keeps in Pult
//! ([`Labels`]), and the order the CLI's picker shows the rows in ([`pick_order()`], pure).

mod labels;
mod model;
mod pick;
mod resolve;
mod snapshot;

pub use labels::{Labels, MAX_TITLE_CHARS};
pub use model::{
    Doing, JobState, Place, ProcessKind, Session, SessionJob, SessionLiveness, Status,
};
pub use pick::{PickOrder, pick_order};
pub use resolve::{RECENT_HOOK_MS, Sources, UNKNOWN_PROJECT, UNTITLED, resolve};
pub use snapshot::{Paths, Snapshotter};
