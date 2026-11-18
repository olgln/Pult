//! The session list: what one row says (`model`), how rows are merged from the history
//! index, the process registry and tmux ([`resolve()`], pure), and the call that reads those
//! sources and merges them ([`Snapshotter`]).

mod model;
mod resolve;
mod snapshot;

pub use model::{Doing, Place, ProcessKind, Session, SessionLiveness, Status};
pub use resolve::{Sources, UNKNOWN_PROJECT, UNTITLED, resolve};
pub use snapshot::{Paths, Snapshotter};
