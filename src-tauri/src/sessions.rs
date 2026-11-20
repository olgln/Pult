//! The session-list side of the window: the live list and opening a session.
//!
//! - `feed`: the list in Tauri state ([`SessionFeed`]): one snapshotter, the window's
//!   subscriber, "send only if changed", and open, seen, rename, archive, remove and cleanup
//!   requests under the same lock.
//! - `watch`: the `session-watch` thread that refreshes the feed when Claude Code's files or
//!   the hook records change, and cleans old records and labels ([`watch_feed`],
//!   [`Timing`]).
//! - `open`: what a click on a row or "New session" does ([`open_session`], [`new_session`]).
//!
//! The decisions themselves live in `pult_core`; nothing here needs a window.

mod feed;
mod open;
mod watch;

pub use feed::SessionFeed;
pub use open::{new_session, open_session};
pub use watch::{Timing, watch_feed};

#[cfg(test)]
pub use feed::Subscriber;

#[cfg(test)]
mod tests;
