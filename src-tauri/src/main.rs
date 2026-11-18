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
mod terminals;
#[cfg(test)]
mod test_support;

use tauri::Manager;

fn main() {
    let app = tauri::Builder::default()
        .plugin(tauri_plugin_notification::init())
        .plugin(tauri_plugin_dialog::init())
        .manage(attach::Attach::from_environment())
        .manage(terminals::Terminals::default())
        .invoke_handler(commands::handler())
        .build(tauri::generate_context!())
        .expect("error while building Pult");
    app.run(|handle, event| {
        if let tauri::RunEvent::Exit = event {
            let closed = handle.state::<terminals::Terminals>().close_all();
            pult_core::log::log(format!("exit: {closed} terminal(s) detached"));
        }
    });
}
