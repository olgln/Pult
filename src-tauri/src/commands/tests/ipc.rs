//! Every command through Tauri's real IPC path: each answers under its name, and unknown
//! commands or bad arguments are refused before any command runs.

use serde_json::{Value, json};
use tauri::Manager;

use pult_core::testing::PrivateServer;

use super::{invoke, window};
use crate::terminal::{Attach, Terminals};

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

    server.query(&["new-session", "-d", "-s", "work", "/bin/sh"]);
    let id = invoke(
        &w,
        "terminal_open",
        json!({ "tmuxSession": "work", "cols": 80, "rows": 24, "onData": "__CHANNEL__:7" }),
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
    assert_eq!(
        invoke(&w, "open_in_editor", json!({ "id": "x" })),
        Err(json!(crate::editor::NOT_LISTED))
    );
    assert_eq!(
        invoke(&w, "session_remove", json!({ "id": "x" })),
        Err(json!(pult_core::launch::NOT_LISTED))
    );
    let defaults = serde_json::to_value(pult_core::prefs::Prefs::default()).unwrap();
    assert_eq!(invoke(&w, "prefs_get", json!({})), Ok(defaults));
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
    let no_session = json!({ "cols": 80, "rows": 24, "onData": "__CHANNEL__:7" });
    assert!(invoke(&w, "terminal_open", no_session).is_err());
    assert!(invoke(&w, "session_open", json!({})).is_err());
    assert!(invoke(&w, "session_open", json!({ "id": 7 })).is_err());
    assert!(invoke(&w, "session_new", json!({ "cwd": "/" })).is_err());
    assert!(invoke(&w, "session_new", json!({ "extra": [] })).is_err());
    assert!(invoke(&w, "session_seen", json!({})).is_err());
    assert!(invoke(&w, "session_seen", json!({ "id": 7 })).is_err());
    assert!(invoke(&w, "session_rename", json!({ "id": "x" })).is_err());
    assert!(invoke(&w, "session_rename", json!({ "title": "x" })).is_err());
    assert!(invoke(&w, "session_rename", json!({ "id": "x", "title": 7 })).is_err());
    assert!(invoke(&w, "session_archive", json!({ "id": "x" })).is_err());
    assert!(invoke(&w, "session_archive", json!({ "archived": true })).is_err());
    assert!(
        invoke(
            &w,
            "session_archive",
            json!({ "id": "x", "archived": "yes" })
        )
        .is_err()
    );
    assert!(invoke(&w, "session_remove", json!({})).is_err());
    assert!(invoke(&w, "session_remove", json!({ "id": 7 })).is_err());
    assert!(invoke(&w, "open_link", json!({})).is_err());
    assert!(invoke(&w, "open_in_editor", json!({})).is_err());
    assert!(invoke(&w, "open_in_editor", json!({ "id": 7 })).is_err());
    assert!(invoke(&w, "watch_sessions", json!({})).is_err());
    assert!(invoke(&w, "watch_sessions", json!({ "onChange": 7 })).is_err());
    assert!(invoke(&w, "prefs_set", json!({})).is_err());
    assert!(invoke(&w, "prefs_set", json!({ "prefs": 7 })).is_err());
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
