//! Window bootstrap. Keep this file free of logic: everything testable lives in other
//! modules or in `pult-core`.

mod attach;
mod commands;
#[cfg(test)]
mod config_tests;
#[cfg(test)]
mod ipc_tests;
mod links;
mod pty;
#[cfg(test)]
mod pty_tmux_tests;
mod sessions;
mod terminals;
#[cfg(test)]
mod test_support;
mod watch;
#[cfg(test)]
mod watch_tests;

use tauri::Manager;

fn main() {
    let path_var = std::env::var_os("PATH");
    let home = std::env::home_dir().unwrap_or_else(|| "/".into());
    let tmux = pult_core::tmux::locate(path_var.as_deref()).map(pult_core::tmux::Tmux::new);
    let feed = sessions::SessionFeed::new(pult_core::snapshot::Paths::from_home(&home), tmux);
    let attach = attach::Attach::new(path_var.as_deref(), Some(home));
    let launcher = attach.launcher(path_var.as_deref());
    let mut watch = watch::spawn_for(feed.clone(), watch::Timing::DEFAULT);
    let app = tauri::Builder::default()
        .plugin(tauri_plugin_notification::init())
        .plugin(tauri_plugin_dialog::init())
        .manage(attach)
        .manage(launcher)
        .manage(terminals::Terminals::default())
        .manage(feed)
        .invoke_handler(commands::handler())
        .build(tauri::generate_context!())
        .expect("error while building Pult");
    app.run(move |handle, event| {
        if let tauri::RunEvent::Exit = event {
            let closed = handle.state::<terminals::Terminals>().close_all();
            pult_core::log::log(format!("exit: {closed} terminal(s) detached"));
            if let Some(watch) = watch.take() {
                watch.stop();
            }
        }
    });
}
