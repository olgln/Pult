//! Window bootstrap: builds the state, registers the commands, starts the watcher and stops
//! it again on exit. Keep this file free of logic: everything testable lives in the modules
//! below or in `pult-core`.
//!
//! - `app`: the shared state, built from the environment.
//! - `commands`: the IPC surface, every command the UI may invoke.
//! - `terminal`: real terminals attached to tmux sessions.
//! - `sessions`: the live session list and opening a session.
//! - `editor`: "Open in VS Code" (the folder in VS Code, the attach command copied).

mod app;
mod commands;
mod editor;
mod sessions;
mod terminal;
#[cfg(test)]
mod test_support;

use tauri::Manager;

fn main() {
    let path_var = std::env::var_os("PATH");
    let home = std::env::home_dir().unwrap_or_else(|| "/".into());
    let state = app::AppState::new(path_var.as_deref(), home);
    let mut watch = sessions::watch_feed(state.feed.clone(), sessions::Timing::DEFAULT);
    let builder = tauri::Builder::default()
        .plugin(tauri_plugin_notification::init())
        .plugin(tauri_plugin_dialog::init());
    let app = state
        .manage(builder)
        .invoke_handler(commands::handler())
        .build(tauri::generate_context!())
        .expect("error while building Pult");
    app.run(move |handle, event| {
        if let tauri::RunEvent::Exit = event {
            let closed = handle.state::<terminal::Terminals>().close_all();
            pult_core::log::log(format!("exit: {closed} terminal(s) detached"));
            if let Some(watch) = watch.take() {
                watch.stop();
            }
        }
    });
}
