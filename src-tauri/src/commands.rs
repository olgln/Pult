//! The IPC surface: every command the UI may invoke, by name. Each one is thin: it checks
//! its arguments and makes one call into `terminal`, `sessions` or `pult-core`.
//!
//! - `app`: `app_version`.
//! - `sessions`: `watch_sessions`, `session_open`, `session_new`, `session_seen`,
//!   `session_rename`, `session_archive`, `session_remove`. The open commands answer with
//!   `pult_core::launch::Opened` as JSON, tagged by `result` (`attach`, `elsewhere`,
//!   `unknown`); `Err` only for internal failures. `session_seen` answers nothing, or `Err`
//!   when the seen file cannot be written; `session_rename` (`id`, `title`; blank restores
//!   the automatic title) and `session_archive` (`id`, `archived`) answer nothing, or `Err`
//!   with a message for the user on an invalid id or an unwritable labels file.
//!   `session_remove` (`id`) runs `claude rm` on the stopped background job of the session
//!   and answers with its message, or `Err` with a message for the user.
//! - `editor`: `open_in_editor`, the session's folder in VS Code; answers
//!   `{"copied": "pult attach …"}` or `{"copied": null}`, `Err` with a message for the user.
//! - `prefs`: `prefs_get`, `prefs_set`, Pult's own preferences
//!   (`{"optionIsMeta", "renderer", "notifications", "historyPerProject"}`); `prefs_set`
//!   answers with what it saved, `Err` with a message for the user when it cannot write.
//! - `terminal`: `terminal_open`, `terminal_write`, `terminal_resize`, `terminal_close`,
//!   `open_link`. Output travels as raw bytes over a channel (see `terminal::channel_sink`).
//!
//! Command and argument names are the UI's (`ui/src/lib/backend/*.ts`): renaming one here
//! breaks the window.

mod app;
mod editor;
mod prefs;
mod sessions;
mod terminal;

/// Every command the UI may invoke.
pub fn handler<R: tauri::Runtime>() -> impl Fn(tauri::ipc::Invoke<R>) -> bool + Send + Sync + 'static
{
    tauri::generate_handler![
        app::app_version,
        sessions::session_open,
        sessions::session_new,
        sessions::session_seen,
        sessions::session_rename,
        sessions::session_archive,
        sessions::session_remove,
        terminal::terminal_open,
        terminal::terminal_write,
        terminal::terminal_resize,
        terminal::terminal_close,
        terminal::open_link,
        editor::open_in_editor,
        prefs::prefs_get,
        prefs::prefs_set,
        sessions::watch_sessions,
    ]
}

#[cfg(test)]
mod tests;
