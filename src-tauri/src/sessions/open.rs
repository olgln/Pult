//! What a click on a session row or "New session" does: the launcher from
//! `pult_core::launch` decides and acts, the result is logged, and after a start the list is
//! refreshed so the sidebar shows the new session soon.

use std::path::Path;

use pult_core::launch::{Launcher, Opened};
use pult_core::log::log;

use super::SessionFeed;

/// Opens conversation `id`: attaches to what runs it, or resumes it when nothing does.
/// Never starts a second copy (the check runs under the feed's lock).
pub fn open_session(feed: &SessionFeed, launcher: &Launcher, id: &str) -> Opened {
    let opened = feed.open(launcher, id);
    settle(feed, &format!("session {id}"), opened)
}

/// Starts a new conversation in folder `cwd`, with extra `claude` flags.
pub fn new_session(
    feed: &SessionFeed,
    launcher: &Launcher,
    cwd: &Path,
    extra: &[String],
) -> Opened {
    let opened = launcher.new_session(cwd, extra);
    settle(feed, "new session", opened)
}

/// Logs the result and, after a start, refreshes the list.
fn settle(feed: &SessionFeed, what: &str, opened: Opened) -> Opened {
    log(format!("{what}: {}", describe(&opened)));
    if matches!(opened, Opened::Attach { started: true, .. }) {
        feed.refresh();
    }
    opened
}

/// One log line's worth of an open result.
pub(super) fn describe(opened: &Opened) -> String {
    match opened {
        Opened::Attach {
            tmux_session,
            started,
        } => format!("attach to {tmux_session} (started: {started})"),
        Opened::Elsewhere { message } => format!("elsewhere: {message}"),
        Opened::Unknown { message } => format!("unknown: {message}"),
    }
}
