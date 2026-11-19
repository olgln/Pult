//! `prefs_get` and `prefs_set` over IPC, on a temp home: defaults without a file, a round
//! trip through the file, clamping, an unwritable file and refused argument shapes.

use serde_json::{Value, json};
use tauri::test::MockRuntime;
use tauri::webview::WebviewWindow;

use pult_core::prefs::{HISTORY_PER_PROJECT_MAX, HISTORY_PER_PROJECT_MIN, Prefs, prefs_file};

use super::{invoke, window_with};
use crate::app::launcher_for;
use crate::sessions::SessionFeed;
use crate::terminal::Attach;
use crate::test_support::TempHome;

/// A mock window whose home folder is `home`, with a tmux that does not exist.
fn window_at(home: &TempHome) -> (tauri::App<MockRuntime>, WebviewWindow<MockRuntime>) {
    let tmux = pult_core::tmux::Tmux::new("/nonexistent/tmux");
    let attach = Attach {
        tmux: tmux.clone(),
        home: home.path().to_path_buf(),
    };
    window_with(
        attach,
        launcher_for(tmux, None),
        SessionFeed::new(home.paths(), None),
    )
}

fn prefs(history: i64) -> Value {
    json!({
        "optionIsMeta": false,
        "renderer": "dom",
        "notifications": false,
        "historyPerProject": history,
    })
}

#[test]
fn prefs_get_without_a_file_answers_the_defaults() {
    let home = TempHome::empty();
    let (_app, w) = window_at(&home);
    let defaults = serde_json::to_value(Prefs::default()).unwrap();
    assert_eq!(
        defaults,
        json!({ "optionIsMeta": true, "renderer": "webgl", "notifications": true,
                "historyPerProject": 5 })
    );
    assert_eq!(invoke(&w, "prefs_get", json!({})), Ok(defaults));
    assert!(!prefs_file(home.path()).exists());
}

#[test]
fn prefs_set_saves_what_prefs_get_then_reads() {
    let home = TempHome::empty();
    let (_app, w) = window_at(&home);
    let wanted = prefs(12);
    assert_eq!(
        invoke(&w, "prefs_set", json!({ "prefs": wanted })),
        Ok(wanted.clone())
    );
    assert!(prefs_file(home.path()).is_file());
    assert_eq!(invoke(&w, "prefs_get", json!({})), Ok(wanted));
}

#[test]
fn prefs_set_clamps_an_out_of_range_count() {
    let home = TempHome::empty();
    let (_app, w) = window_at(&home);
    let saved = invoke(&w, "prefs_set", json!({ "prefs": prefs(999) })).unwrap();
    assert_eq!(saved["historyPerProject"], json!(HISTORY_PER_PROJECT_MAX));
    let read = invoke(&w, "prefs_get", json!({})).unwrap();
    assert_eq!(read["historyPerProject"], json!(HISTORY_PER_PROJECT_MAX));
    let saved = invoke(&w, "prefs_set", json!({ "prefs": prefs(0) })).unwrap();
    assert_eq!(saved["historyPerProject"], json!(HISTORY_PER_PROJECT_MIN));
}

#[test]
fn prefs_set_reports_a_file_it_cannot_write() {
    let home = TempHome::empty();
    // A plain file where the folder should be: the folder cannot be made.
    std::fs::write(home.path().join(".pult"), "").unwrap();
    let (_app, w) = window_at(&home);
    let refused = invoke(&w, "prefs_set", json!({ "prefs": prefs(5) })).unwrap_err();
    let message = refused.as_str().unwrap();
    assert!(
        message.starts_with("Cannot save the settings: "),
        "{message}"
    );
    assert_eq!(
        invoke(&w, "prefs_get", json!({})),
        Ok(serde_json::to_value(Prefs::default()).unwrap())
    );
}

#[test]
fn prefs_set_refuses_a_bad_argument_shape() {
    let home = TempHome::empty();
    let (_app, w) = window_at(&home);
    assert!(invoke(&w, "prefs_set", json!({})).is_err());
    assert!(invoke(&w, "prefs_set", json!({ "settings": prefs(5) })).is_err());
    let mut wrong_type = prefs(5);
    wrong_type["notifications"] = json!("yes");
    assert!(invoke(&w, "prefs_set", json!({ "prefs": wrong_type })).is_err());
    let mut wrong_renderer = prefs(5);
    wrong_renderer["renderer"] = json!("canvas");
    assert!(invoke(&w, "prefs_set", json!({ "prefs": wrong_renderer })).is_err());
    assert!(invoke(&w, "prefs_set", json!({ "prefs": { "renderer": "dom" } })).is_err());
    assert!(!prefs_file(home.path()).exists());
}
