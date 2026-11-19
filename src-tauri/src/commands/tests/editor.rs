//! `open_in_editor` over IPC, refused before anything runs: the real VS Code and clipboard
//! are never used here (the hand-off itself is tested with stand-ins in `editor/tests`).

use serde_json::json;

use super::{invoke, window_on};
use crate::editor::{FOLDER_GONE, NOT_LISTED};
use crate::sessions::SessionFeed;
use crate::test_support::TempHome;

const ID: &str = "aaaaaaaa-0000-4000-8000-000000000001";

#[test]
fn open_in_editor_refuses_a_missing_session_or_folder() {
    let home = TempHome::empty();
    let (_app, w) = window_on(SessionFeed::new(home.paths(), None));
    let args = json!({ "id": ID });
    assert_eq!(
        invoke(&w, "open_in_editor", args.clone()),
        Err(json!(NOT_LISTED))
    );
    home.add_history(ID, &home.path().join("gone"));
    assert_eq!(invoke(&w, "open_in_editor", args), Err(json!(FOLDER_GONE)));
}
