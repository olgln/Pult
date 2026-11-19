//! `prefs_get` and `prefs_set` over IPC, on a temp home: defaults without a file, a round
//! trip through the file, the retired history count ignored, an unwritable file and refused
//! argument shapes.

use serde_json::{Value, json};
use tauri::test::MockRuntime;
use tauri::webview::WebviewWindow;

use pult_core::prefs::{Prefs, prefs_file};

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

fn prefs() -> Value {
    json!({
        "optionIsMeta": false,
        "renderer": "dom",
        "notifications": false,
    })
}

#[test]
fn prefs_get_without_a_file_answers_the_defaults() {
    let home = TempHome::empty();
    let (_app, w) = window_at(&home);
    let defaults = serde_json::to_value(Prefs::default()).unwrap();
    assert_eq!(
        defaults,
        json!({ "optionIsMeta": true, "renderer": "webgl", "notifications": true })
    );
    assert_eq!(invoke(&w, "prefs_get", json!({})), Ok(defaults));
    assert!(!prefs_file(home.path()).exists());
}

#[test]
fn prefs_set_saves_what_prefs_get_then_reads() {
    let home = TempHome::empty();
    let (_app, w) = window_at(&home);
    let wanted = prefs();
    assert_eq!(
        invoke(&w, "prefs_set", json!({ "prefs": wanted })),
        Ok(wanted.clone())
    );
    assert!(prefs_file(home.path()).is_file());
    assert_eq!(invoke(&w, "prefs_get", json!({})), Ok(wanted));
}

#[test]
fn prefs_set_ignores_the_retired_history_count() {
    let home = TempHome::empty();
    let (_app, w) = window_at(&home);
    let mut old = prefs();
    old["historyPerProject"] = json!(12);
    assert_eq!(
        invoke(&w, "prefs_set", json!({ "prefs": old })),
        Ok(prefs())
    );
    let text = std::fs::read_to_string(prefs_file(home.path())).unwrap();
    assert!(!text.contains("historyPerProject"), "{text:?}");
}

#[test]
fn prefs_set_reports_a_file_it_cannot_write() {
    let home = TempHome::empty();
    // A plain file where the folder should be: the folder cannot be made.
    std::fs::write(home.path().join(".pult"), "").unwrap();
    let (_app, w) = window_at(&home);
    let refused = invoke(&w, "prefs_set", json!({ "prefs": prefs() })).unwrap_err();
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
    assert!(invoke(&w, "prefs_set", json!({ "settings": prefs() })).is_err());
    let mut wrong_type = prefs();
    wrong_type["notifications"] = json!("yes");
    assert!(invoke(&w, "prefs_set", json!({ "prefs": wrong_type })).is_err());
    let mut wrong_renderer = prefs();
    wrong_renderer["renderer"] = json!("canvas");
    assert!(invoke(&w, "prefs_set", json!({ "prefs": wrong_renderer })).is_err());
    assert!(invoke(&w, "prefs_set", json!({ "prefs": { "renderer": "dom" } })).is_err());
    assert!(!prefs_file(home.path()).exists());
}
