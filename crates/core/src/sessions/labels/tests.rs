//! Labels: the file round trip, lenient loading, how a title is cleaned and which ids are
//! refused.

use std::os::unix::fs::PermissionsExt;

use super::*;
use crate::safe_id::MAX_ID_BYTES;
use crate::testing::TempDir;
use std::fs;

const ID: &str = "11111111-0000-4000-8000-000000000001";
const OTHER: &str = "22222222-0000-4000-8000-000000000002";

fn file(dir: &TempDir) -> std::path::PathBuf {
    dir.path().join("pult").join("sessions.json")
}

#[test]
fn round_trip_through_the_file() {
    let dir = TempDir::new("labels");
    let path = file(&dir);
    assert_eq!(Labels::load(&path), Labels::default(), "no file, no labels");

    let mut labels = Labels::default();
    assert!(labels.rename(ID, "Billing export"));
    assert!(labels.set_archived(OTHER, true));
    labels.save(&path).unwrap();

    let back = Labels::load(&path);
    assert_eq!(back, labels);
    assert_eq!(back.title(ID), Some("Billing export"));
    assert_eq!(back.title(OTHER), None);
    assert!(back.is_archived(OTHER));
    assert!(!back.is_archived(ID));
    let text = fs::read_to_string(&path).unwrap();
    let json: Value = serde_json::from_str(&text).unwrap();
    assert_eq!(
        json,
        json!({ "titles": { ID: "Billing export" }, "archived": [OTHER] })
    );
    assert!(text.ends_with('\n'));
    let mode = fs::metadata(&path).unwrap().permissions().mode();
    assert_eq!(mode & 0o777, 0o600);
}

#[test]
fn load_skips_what_it_cannot_use() {
    let dir = TempDir::new("labels-garbage");
    let path = file(&dir);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    for garbage in [
        "",
        "not json",
        "[1, 2]",
        "42",
        r#"{"titles": 1, "archived": {}}"#,
    ] {
        fs::write(&path, garbage).unwrap();
        assert_eq!(Labels::load(&path), Labels::default(), "{garbage:?}");
    }

    let text = json!({
        "titles": { ID: "  kept\n title ", OTHER: 7, "bad id": "x", "blank": " \t " },
        "archived": [OTHER, 5, null, "../escape", ""],
        "unknown": true,
    });
    fs::write(&path, text.to_string()).unwrap();
    let labels = Labels::load(&path);
    assert_eq!(labels.title(ID), Some("kept title"));
    assert_eq!(labels.title(OTHER), None);
    assert_eq!(labels.title("blank"), None);
    assert!(labels.is_archived(OTHER));
    assert_eq!(labels.archived.len(), 1);
    assert_eq!(labels.titles.len(), 1);
}

#[test]
fn rename_cleans_the_title() {
    let mut labels = Labels::default();
    assert!(labels.rename(ID, "  fix\tthe\u{7}\n\n login  flow "));
    assert_eq!(labels.title(ID), Some("fix the login flow"));
    assert!(!labels.rename(ID, "fix the login flow"), "same title");
    assert!(
        !labels.rename(ID, " fix  the login flow\n"),
        "same after clean-up"
    );
    assert!(labels.rename(ID, "Починить вход"));
    assert_eq!(labels.title(ID), Some("Починить вход"));

    let long = "я".repeat(MAX_TITLE_CHARS + 30);
    assert!(labels.rename(ID, &long));
    assert_eq!(labels.title(ID), Some("я".repeat(MAX_TITLE_CHARS).as_str()));

    // A cut that ends on a space leaves no trailing space.
    let spaced = format!("{} tail", "a".repeat(MAX_TITLE_CHARS - 1));
    assert!(labels.rename(ID, &spaced));
    assert_eq!(
        labels.title(ID),
        Some("a".repeat(MAX_TITLE_CHARS - 1).as_str())
    );
}

#[test]
fn a_blank_title_removes_the_users_title() {
    let mut labels = Labels::default();
    assert!(!labels.rename(ID, "   "), "nothing to remove");
    assert!(labels.rename(ID, "Mine"));
    assert!(labels.rename(ID, " \n\t\u{0} "));
    assert_eq!(labels.title(ID), None);
    assert_eq!(labels, Labels::default());
}

#[test]
fn set_archived_reports_changes() {
    let mut labels = Labels::default();
    assert!(!labels.set_archived(ID, false));
    assert!(labels.set_archived(ID, true));
    assert!(!labels.set_archived(ID, true));
    assert!(labels.is_archived(ID));
    assert!(labels.set_archived(ID, false));
    assert!(!labels.is_archived(ID));
}

#[test]
fn bad_ids_are_refused() {
    let long = "a".repeat(MAX_ID_BYTES + 1);
    let mut labels = Labels::default();
    for id in [
        "",
        "has space",
        "../up",
        "a/b",
        "dot.ted",
        "ид",
        long.as_str(),
    ] {
        assert!(!labels.rename(id, "Title"), "{id:?}");
        assert!(!labels.set_archived(id, true), "{id:?}");
    }
    assert_eq!(labels, Labels::default());
    let longest = "a".repeat(MAX_ID_BYTES);
    assert!(labels.rename(&longest, "Title"));
    assert!(labels.set_archived("under_score-and-dash", true));
}

#[test]
fn retain_drops_gone_conversations() {
    let mut labels = Labels::default();
    labels.rename(ID, "One");
    labels.rename(OTHER, "Two");
    labels.set_archived(OTHER, true);
    assert_eq!(labels.retain(|_| true), 0);
    assert_eq!(labels.retain(|id| id == ID), 2);
    assert_eq!(labels.title(ID), Some("One"));
    assert_eq!(labels.title(OTHER), None);
    assert!(!labels.is_archived(OTHER));

    let mut archived_only = Labels::default();
    archived_only.set_archived(ID, true);
    assert_eq!(archived_only.retain(|_| false), 1);
    assert_eq!(archived_only, Labels::default());
}

#[test]
fn save_reports_a_path_it_cannot_write() {
    let dir = TempDir::new("labels-blocked");
    let blocker = dir.path().join("blocker");
    fs::write(&blocker, "file").unwrap();
    assert!(
        Labels::default()
            .save(&blocker.join("sessions.json"))
            .is_err()
    );
    assert_eq!(fs::read_to_string(&blocker).unwrap(), "file");
}
