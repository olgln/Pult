//! The IPC surface: every command the UI may invoke, by name. Each one is thin: it checks
//! its arguments and makes one call into `terminal`, `sessions` or `pult-core`.
//!
//! - `app`: `app_version`.
//! - `sessions`: `watch_sessions`, `session_open`, `session_new`, `session_seen`. The open
//!   commands answer with `pult_core::launch::Opened` as JSON, tagged by `result` (`attach`,
//!   `elsewhere`, `unknown`); `Err` only for internal failures. `session_seen` answers
//!   nothing, or `Err` when the seen file cannot be written.
//! - `terminal`: `terminal_open`, `terminal_write`, `terminal_resize`, `terminal_close`,
//!   `open_link`. Output travels as raw bytes over a channel (see `terminal::channel_sink`).
//!
//! Command and argument names are the UI's (`ui/src/lib/backend/*.ts`): renaming one here
//! breaks the window.

mod app;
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
        terminal::terminal_open,
        terminal::terminal_write,
        terminal::terminal_resize,
        terminal::terminal_close,
        terminal::open_link,
        sessions::watch_sessions,
    ]
}

#[cfg(test)]
mod tests;
