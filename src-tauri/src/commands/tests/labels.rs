//! `session_rename` and `session_archive` over IPC: the change reaches the list at once, a
//! blank title restores the automatic one, and a refused id or an unwritable labels file
//! answers with a message for the user.

use serde_json::{Value, json};

use super::setup::ID_A;
use super::{invoke, window_on};
use crate::sessions::SessionFeed;
use crate::test_support::{TempHome, recording_subscriber};

fn error_of(result: Result<Value, Value>) -> String {
    let error = result.unwrap_err();
    error.as_str().expect("an error message").to_string()
}

#[test]
fn session_rename_and_session_archive_push_the_changed_list() {
    let home = TempHome::with_fixtures();
    home.add_live_entry(ID_A);
    let feed = SessionFeed::new(home.paths(), None);
    let (_app, w) = window_on(feed.clone());
    let (sub, lists) = recording_subscriber();
    feed.subscribe(sub);
    let automatic = lists.row(ID_A).expect("the live row").title;

    let rename = |title: &str| invoke(&w, "session_rename", json!({ "id": ID_A, "title": title }));
    assert_eq!(rename("Release notes"), Ok(Value::Null));
    assert_eq!(lists.row(ID_A).unwrap().title, "Release notes");
    assert_eq!(rename(""), Ok(Value::Null));
    assert_eq!(lists.row(ID_A).unwrap().title, automatic);

    let archive = |archived: bool| {
        invoke(
            &w,
            "session_archive",
            json!({ "id": ID_A, "archived": archived }),
        )
    };
    assert_eq!(archive(true), Ok(Value::Null));
    assert!(lists.row(ID_A).unwrap().archived);
    assert_eq!(archive(false), Ok(Value::Null));
    assert!(!lists.row(ID_A).unwrap().archived);
    assert_eq!(lists.len(), 5, "the first list and one per change");
}

#[test]
fn a_refused_id_or_an_unwritable_labels_file_answers_with_a_message() {
    let home = TempHome::empty();
    let (_app, w) = window_on(SessionFeed::new(home.paths(), None));
    let error = error_of(invoke(
        &w,
        "session_rename",
        json!({ "id": "../x", "title": "T" }),
    ));
    assert!(error.starts_with("Cannot rename the session: "), "{error}");
    assert!(error.contains("not a conversation id"), "{error}");
    let args = json!({ "id": "", "archived": true });
    let error = error_of(invoke(&w, "session_archive", args));
    assert!(error.starts_with("Cannot archive the session: "), "{error}");

    // A file where the `.pult` folder belongs: nothing can be written under it.
    let pult = home.paths().labels_file.parent().unwrap().to_path_buf();
    std::fs::write(&pult, "").unwrap();
    let error = error_of(invoke(
        &w,
        "session_rename",
        json!({ "id": ID_A, "title": "T" }),
    ));
    assert!(error.starts_with("Cannot rename the session: "), "{error}");
    let args = json!({ "id": ID_A, "archived": true });
    let error = error_of(invoke(&w, "session_archive", args));
    assert!(error.starts_with("Cannot archive the session: "), "{error}");
}
