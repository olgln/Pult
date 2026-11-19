//! The session list: what one row says (`model`), how rows are merged from the history
//! index, the process registry, tmux and the hook records ([`resolve()`], pure), and the
//! call that reads those sources and merges them ([`Snapshotter`]), and the order the CLI's
//! picker shows the rows in ([`pick_order()`], pure).

mod model;
mod pick;
mod resolve;
mod snapshot;

pub use model::{Doing, Place, ProcessKind, Session, SessionLiveness, Status};
pub use pick::{PickOrder, pick_order};
pub use resolve::{RECENT_HOOK_MS, Sources, UNKNOWN_PROJECT, UNTITLED, resolve};
pub use snapshot::{Paths, Snapshotter};
