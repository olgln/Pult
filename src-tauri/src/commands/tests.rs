//! Tests of the invoke commands, one file per command group (`labels`: rename and
//! archive; `remove`: removing a stopped job), plus `ipc` (every command through Tauri's
//! real IPC path) and `setup` (a private tmux server, a temp home and a stand-in `claude`
//! behind a mock window). Command and argument names are the ones the UI sends
//! (`ui/src/lib/backend/terminal.ts`, `sessions.ts`, `app.ts`).
//!
//! Every test uses a private tmux server or none, a temp home and, where something is
//! started, a stand-in for `claude`; nothing is left running. This file holds the mock
//! runtime helpers they share.

use serde_json::Value;
use tauri::Manager;
use tauri::ipc::{CallbackFn, InvokeBody};
use tauri::test::{
    INVOKE_KEY, MockRuntime, get_ipc_response, mock_app, mock_builder, mock_context, noop_assets,
};
use tauri::webview::{InvokeRequest, WebviewWindow, WebviewWindowBuilder};

use pult_core::launch::Launcher;

use crate::app::{AppState, launcher_for};
use crate::sessions::SessionFeed;
use crate::terminal::{Attach, Terminals};
use crate::test_support::TempHome;

mod app;
mod editor;
mod ipc;
mod labels;
mod prefs;
mod remove;
mod sessions;
mod setup;
mod terminal;

/// An app without a window holding `attach` and an empty table of terminals, for calling
/// the terminal commands directly.
fn app_with(attach: Attach) -> tauri::App<MockRuntime> {
    let app = mock_app();
    app.manage(attach);
    app.manage(Terminals::default());
    app
}

/// A mock window on `attach` whose launcher starts nothing and whose feed is an empty home.
fn window(attach: Attach) -> (tauri::App<MockRuntime>, WebviewWindow<MockRuntime>) {
    let launcher = launcher_for(attach.tmux.clone(), None);
    window_with(
        attach,
        launcher,
        SessionFeed::new(TempHome::empty().paths(), None),
    )
}

/// A mock window on `feed` with a tmux that does not exist: for the commands that only
/// read or mark the list.
fn window_on(feed: SessionFeed) -> (tauri::App<MockRuntime>, WebviewWindow<MockRuntime>) {
    let tmux = pult_core::tmux::Tmux::new("/nonexistent/tmux");
    let attach = Attach {
        tmux: tmux.clone(),
        home: "/".into(),
    };
    window_with(attach, launcher_for(tmux, None), feed)
}

/// A mock window with the app's state and every command registered, as `main` builds it.
fn window_with(
    attach: Attach,
    launcher: Launcher,
    feed: SessionFeed,
) -> (tauri::App<MockRuntime>, WebviewWindow<MockRuntime>) {
    let state = AppState {
        attach,
        launcher,
        feed,
    };
    let app = state
        .manage(mock_builder())
        .invoke_handler(super::handler())
        .build(mock_context(noop_assets()))
        .expect("mock app");
    let window = WebviewWindowBuilder::new(&app, "main", Default::default())
        .build()
        .expect("mock window");
    (app, window)
}

/// Invokes `cmd` with JSON `args` as the UI would; the answer or the error as JSON.
fn invoke(window: &WebviewWindow<MockRuntime>, cmd: &str, args: Value) -> Result<Value, Value> {
    let request = InvokeRequest {
        cmd: cmd.into(),
        callback: CallbackFn(0),
        error: CallbackFn(1),
        url: "tauri://localhost".parse().unwrap(),
        body: InvokeBody::Json(args),
        headers: Default::default(),
        invoke_key: INVOKE_KEY.to_string(),
    };
    get_ipc_response(window, request).map(|body| body.deserialize().unwrap())
}
