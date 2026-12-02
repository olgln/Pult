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
    // An app started from Finder or the Dock gets launchd's minimal PATH and no LANG; take
    // them from the login shell so the tmux server and every `claude` in it get them too.
    if pult_core::login_env::launched_by_launchd(std::os::unix::process::parent_id()) {
        for (name, value) in pult_core::login_env::recover(|name| std::env::var(name).ok()) {
            // SAFETY: no other thread exists yet, so nothing reads the environment meanwhile.
            unsafe { std::env::set_var(name, value) };
        }
    }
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
