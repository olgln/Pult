//! Commands of the session list: the live list, opening or starting a session, and marking
//! a finished turn as seen.

use std::path::Path;

use pult_core::launch::{Launcher, Opened};
use pult_core::log::log;
use pult_core::sessions::Session;
use tauri::State;
use tauri::ipc::Channel;

use crate::sessions::{SessionFeed, new_session, open_session};

/// Sends the session list on `on_change` at once and again whenever it changes. A later
/// call (a reloaded window) replaces the channel.
#[tauri::command(async)]
pub fn watch_sessions(feed: State<'_, SessionFeed>, on_change: Channel<Vec<Session>>) {
    let count = feed.subscribe(Box::new(move |list| on_change.send(list.to_vec()).is_ok()));
    log(format!("sessions: watching, {count} session(s) sent"));
}

/// Click on a session row: attaches to the tmux session that runs it, or resumes it in a
/// new owned tmux session when nothing runs it. Never starts a second copy.
#[tauri::command(async)]
pub fn session_open(
    feed: State<'_, SessionFeed>,
    launcher: State<'_, Launcher>,
    id: String,
) -> Result<Opened, String> {
    Ok(open_session(&feed, &launcher, &id))
}

/// "New session": a new conversation in folder `cwd`, with extra `claude` flags.
#[tauri::command(async)]
pub fn session_new(
    feed: State<'_, SessionFeed>,
    launcher: State<'_, Launcher>,
    cwd: String,
    extra: Vec<String>,
) -> Result<Opened, String> {
    Ok(new_session(&feed, &launcher, Path::new(&cwd), &extra))
}

/// The user looked at conversation `id`: a finished turn shows as idle from now on, and the
/// changed list is sent at once. `Err` (logged) when the seen file cannot be written.
#[tauri::command(async)]
pub fn session_seen(feed: State<'_, SessionFeed>, id: String) -> Result<(), String> {
    feed.mark_seen(&id).map_err(|err| {
        log(format!("sessions: cannot mark {id} as seen: {err}"));
        format!("cannot mark the session as seen: {err}")
    })
}
