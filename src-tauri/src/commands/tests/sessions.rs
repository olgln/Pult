//! `watch_sessions`, `session_open`, `session_new` and `session_seen` over IPC: the list
//! reaches the channel, a click resumes once and then attaches, nothing starts a second
//! copy, and a seen turn turns idle with the list pushed at once.

use serde_json::{Value, json};
use tauri::Manager;

use pult_core::hooks::state::HookStatus;
use pult_core::launch::{CLAUDE_NOT_FOUND, ElsewhereReason};
use pult_core::sessions::Status;
use pult_core::testing::{hook_record, session_name};
use pult_core::time::now_ms;

use super::super::terminal::{terminal_close, terminal_write};
use super::setup::{ID_A, ID_B, Setup, WAIT, attached, unknown};
use super::{invoke, window_on};

use crate::sessions::SessionFeed;
use crate::test_support::{TempHome, exited, output, recording_subscriber};

#[test]
fn watch_sessions_subscribes_the_channel_and_a_later_call_replaces_it() {
    let home = TempHome::with_fixtures();
    let feed = SessionFeed::new(home.paths(), None);
    let (_app, w) = window_on(feed.clone());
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

#[test]
fn session_seen_turns_a_done_row_idle_and_pushes_the_list() {
    let home = TempHome::with_fixtures();
    home.add_live_entry(ID_A);
    home.add_hook_state(&hook_record(ID_A, HookStatus::Done, now_ms() - 1000));
    let feed = SessionFeed::new(home.paths(), None);
    let (_app, w) = window_on(feed.clone());
    let (sub, lists) = recording_subscriber();
    feed.subscribe(sub);
    assert_eq!(lists.status(ID_A), Some(Status::Done));

    assert_eq!(
        invoke(&w, "session_seen", json!({ "id": ID_A })),
        Ok(Value::Null)
    );
    assert_eq!(lists.len(), 2);
    assert_eq!(lists.status(ID_A), Some(Status::Idle));
}

#[test]
fn session_seen_reports_a_seen_file_that_cannot_be_written() {
    let home = TempHome::empty();
    // A folder where the seen file belongs: the file cannot be renamed over it.
    std::fs::create_dir_all(home.paths().seen_file).unwrap();
    let (_app, w) = window_on(SessionFeed::new(home.paths(), None));
    let error = invoke(&w, "session_seen", json!({ "id": ID_A })).unwrap_err();
    let error = error.as_str().expect("an error message");
    assert!(
        error.starts_with("cannot mark the session as seen: "),
        "{error}"
    );
}

#[test]
fn session_open_resumes_once_and_its_terminal_shows_the_session() {
    let s = Setup::new(true);
    s.home.add_history(ID_A, &s.project());
    assert_eq!(s.open(ID_A), attached("pult-1", true));
    let resumed = format!("stand-in --resume {ID_A}");
    assert!(
        s.server
            .wait_until(WAIT, || s.pane_text("pult-1").contains(&resumed))
    );

    let (id, messages) = s.terminal("pult-1");
    assert!(
        s.server
            .wait_until(WAIT, || output(&messages).contains(&resumed))
    );
    terminal_write(s.app.state(), id, "ping-1\r".into()).unwrap();
    assert!(
        s.server
            .wait_until(WAIT, || output(&messages).contains("ping-1"))
    );

    // A second click attaches to the same session; nothing new is started.
    assert_eq!(s.open(ID_A), attached("pult-1", false));
    assert_eq!(s.sessions(), ["pult-1"]);
    assert_eq!(s.home.stand_in_pids().len(), 1);

    terminal_close(s.app.state(), id);
    assert!(exited(&messages));
    s.finish();
}

#[test]
fn session_open_reports_elsewhere_and_unknown_without_starting() {
    let s = Setup::new(true);
    s.home.add_history(ID_B, &s.project());
    s.home.add_entry_outside_tmux(ID_B);
    let message = ElsewhereReason::OtherTerminal.message();
    assert_eq!(
        s.open(ID_B),
        json!({ "result": "elsewhere", "message": message })
    );
    assert_eq!(
        s.open(ID_A),
        unknown("This session is not in the list any more.")
    );
    assert!(s.sessions().is_empty());
    s.finish();
}

#[test]
fn session_new_starts_in_a_folder_and_refuses_a_missing_one() {
    let s = Setup::new(true);
    assert_eq!(
        s.new_session(&s.project(), &["--model", "x"]),
        attached("pult-1", true)
    );
    assert!(s.server.wait_until(WAIT, || {
        s.pane_text("pult-1").contains("stand-in --model x")
    }));
    let gone = s.project().join("gone");
    let expected = format!("The project folder {} does not exist.", gone.display());
    assert_eq!(s.new_session(&gone, &[]), unknown(&expected));
    assert_eq!(s.sessions(), ["pult-1"]);
    s.finish();
}

#[test]
fn without_claude_nothing_starts_but_a_running_session_is_attached() {
    let s = Setup::new(false);
    s.home.add_history(ID_A, &s.project());
    assert_eq!(s.open(ID_A), unknown(CLAUDE_NOT_FOUND));
    assert_eq!(s.new_session(&s.project(), &[]), unknown(CLAUDE_NOT_FOUND));
    assert!(s.sessions().is_empty());

    // A session that resumes ID_A already runs: it is attached to.
    let sleeper = ["/bin/sleep".to_string(), "600".to_string()];
    let name = session_name("pult-1");
    s.server
        .tmux()
        .create_owned_session(&name, &s.project(), &sleeper, Some(ID_A))
        .unwrap();
    assert_eq!(s.open(ID_A), attached("pult-1", false));
    let (_, messages) = s.terminal("pult-1");
    assert!(!exited(&messages));
    s.finish();
}
