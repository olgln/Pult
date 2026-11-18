//! Tests of the session-list side: `feed` (subscribe, refresh, "send only if changed"),
//! `open` (the log wording) and `watch`, the watcher end to end on a temp home (the watch
//! loop's own tests are next to it, in `sessions/watch/tests`).

mod feed;
mod open;
mod watch;
