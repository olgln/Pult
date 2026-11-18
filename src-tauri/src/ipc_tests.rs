//! The invoke commands through Tauri's real IPC path (mock runtime, no window): command
//! names and argument names are the ones the UI sends (`ui/src/lib/terminal/backend.ts`).

use serde_json::{Value, json};
use tauri::Manager;
use tauri::ipc::{CallbackFn, InvokeBody};
use tauri::test::{
    INVOKE_KEY, MockRuntime, get_ipc_response, mock_builder, mock_context, noop_assets,
};
use tauri::webview::{InvokeRequest, WebviewWindow, WebviewWindowBuilder};

use pult_core::testing::PrivateServer;

use crate::attach::Attach;
use crate::commands;
use crate::sessions::SessionFeed;
use crate::terminals::Terminals;
use crate::test_support::TempHome;

fn window(attach: Attach) -> (tauri::App<MockRuntime>, WebviewWindow<MockRuntime>) {
    window_with(attach, SessionFeed::new(TempHome::empty().paths(), None))
}

fn window_with(
    attach: Attach,
    feed: SessionFeed,
) -> (tauri::App<MockRuntime>, WebviewWindow<MockRuntime>) {
    let app = mock_builder()
        .manage(attach)
        .manage(Terminals::default())
        .manage(feed)
        .invoke_handler(commands::handler())
        .build(mock_context(noop_assets()))
        .expect("mock app");
    let window = WebviewWindowBuilder::new(&app, "main", Default::default())
        .build()
        .expect("mock window");
    (app, window)
}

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

#[test]
fn every_command_answers_over_ipc() {
    let server = PrivateServer::start();
    let (app, w) = window(Attach {
        tmux: server.tmux().clone(),
        home: server.dir().to_path_buf(),
    });
    assert_eq!(
        invoke(&w, "app_version", json!({})),
        Ok(json!(pult_core::version()))
    );

    let id = invoke(
        &w,
        "terminal_open",
        json!({ "cols": 80, "rows": 24, "onData": "__CHANNEL__:7" }),
    )
    .expect("terminal_open");
    let id = id.as_u64().expect("numeric id");
    assert_eq!(app.state::<Terminals>().len(), 1);
    assert_eq!(
        invoke(&w, "terminal_write", json!({ "id": id, "data": "true\r" })),
        Ok(Value::Null)
    );
    assert_eq!(
        invoke(
            &w,
            "terminal_resize",
            json!({ "id": id, "cols": 100, "rows": 30 })
        ),
        Ok(Value::Null)
    );
    assert_eq!(
        invoke(&w, "terminal_close", json!({ "id": id })),
        Ok(Value::Null)
    );
    assert_eq!(app.state::<Terminals>().len(), 0);

    assert_eq!(
        invoke(&w, "terminal_write", json!({ "id": id, "data": "x" })),
        Err(json!("the terminal is closed"))
    );
    let refused = invoke(&w, "open_link", json!({ "url": "file:///" })).unwrap_err();
    assert!(
        refused.as_str().unwrap().contains("not an http(s) link"),
        "{refused}"
    );
}

#[test]
fn unknown_commands_and_bad_arguments_are_refused() {
    let (_app, w) = window(Attach {
        tmux: pult_core::tmux::Tmux::new("/nonexistent/tmux"),
        home: "/".into(),
    });
    assert!(invoke(&w, "terminal_kill_all", json!({})).is_err());
    assert!(invoke(&w, "terminal_close", json!({})).is_err());
    assert!(invoke(&w, "terminal_open", json!({ "rows": 24 })).is_err());
    assert!(invoke(&w, "terminal_open", json!({ "cols": 80, "rows": 24 })).is_err());
    assert!(invoke(&w, "open_link", json!({})).is_err());
    assert!(invoke(&w, "watch_sessions", json!({})).is_err());
    assert!(invoke(&w, "watch_sessions", json!({ "onChange": 7 })).is_err());
    assert!(invoke(&w, "terminal_open", json!({ "cols": 80 })).is_err());
    assert!(
        invoke(
            &w,
            "terminal_resize",
            json!({ "id": 1, "cols": -1, "rows": 1 })
        )
        .is_err()
    );
}

#[test]
fn watch_sessions_subscribes_the_channel_and_a_later_call_replaces_it() {
    let home = TempHome::with_fixtures();
    let feed = SessionFeed::new(home.paths(), None);
    let (_app, w) = window_with(
        Attach {
            tmux: pult_core::tmux::Tmux::new("/nonexistent/tmux"),
            home: "/".into(),
        },
        feed.clone(),
    );
    assert!(!feed.refresh(), "no subscriber before the call");
    assert_eq!(
        invoke(&w, "watch_sessions", json!({ "onChange": "__CHANNEL__:7" })),
        Ok(Value::Null)
    );
    assert!(!feed.refresh(), "unchanged since the first list");
    home.append_to_transcript();
    assert!(feed.refresh(), "a changed list goes to the channel");

    assert_eq!(
        invoke(&w, "watch_sessions", json!({ "onChange": "__CHANNEL__:8" })),
        Ok(Value::Null)
    );
    assert!(!feed.refresh());
}
