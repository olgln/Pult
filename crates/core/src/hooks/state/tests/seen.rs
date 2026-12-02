use crate::hooks::state::Seen;
use crate::testing::TempDir;
use std::fs;
use std::os::unix::fs::PermissionsExt;

const T0: u64 = 1_700_000_000_000;

#[test]
fn a_missing_or_invalid_file_is_empty() {
    let dir = TempDir::new("seen-invalid");
    let path = dir.path().join("seen.json");
    assert_eq!(Seen::load(&path), Seen::default());
    for text in ["", "{oops", "[1, 2]", "42", "null"] {
        fs::write(&path, text).unwrap();
        assert_eq!(Seen::load(&path), Seen::default(), "{text:?}");
    }
}

#[test]
fn entries_that_are_not_milliseconds_are_skipped() {
    let dir = TempDir::new("seen-lenient");
    let path = dir.path().join("seen.json");
    let text = r#"{"good": 1700000000000, "neg": -1, "float": 1.5, "text": "5", "none": null}"#;
    fs::write(&path, text).unwrap();
    let seen = Seen::load(&path);
    assert_eq!(seen.get("good"), Some(T0));
    for id in ["neg", "float", "text", "none", "missing"] {
        assert_eq!(seen.get(id), None, "{id}");
    }
}

#[test]
fn mark_only_moves_forward() {
    let mut seen = Seen::default();
    assert!(seen.mark("a", T0));
    assert_eq!(seen.get("a"), Some(T0));
    assert!(!seen.mark("a", T0), "the same time changes nothing");
    assert!(!seen.mark("a", T0 - 1), "an earlier time is ignored");
    assert_eq!(seen.get("a"), Some(T0));
    assert!(seen.mark("a", T0 + 1));
    assert_eq!(seen.get("a"), Some(T0 + 1));
}

#[test]
fn retain_drops_the_rest_and_says_so() {
    let mut seen = Seen::default();
    seen.mark("keep", T0);
    seen.mark("drop", T0);
    assert!(!seen.retain(|_| true));
    assert!(seen.retain(|id| id == "keep"));
    assert_eq!(seen.get("keep"), Some(T0));
    assert_eq!(seen.get("drop"), None);
    assert!(!seen.retain(|id| id == "keep"));
}

#[test]
fn save_writes_an_object_that_loads_back() {
    let dir = TempDir::new("seen-save");
    let path = dir.path().join("pult/seen.json");
    let mut seen = Seen::default();
    seen.mark("b", T0 + 1);
    seen.mark("a", T0);
    seen.save(&path).unwrap();
    let text = fs::read_to_string(&path).unwrap();
    assert_eq!(text, "{\"a\":1700000000000,\"b\":1700000000001}\n");
    let mode = fs::metadata(&path).unwrap().permissions().mode() & 0o7777;
    assert_eq!(mode, 0o600);
    assert_eq!(Seen::load(&path), seen);
}

#[test]
fn save_reports_a_folder_it_cannot_create() {
    let dir = TempDir::new("seen-save-fails");
    fs::write(dir.path().join("pult"), "a file where the folder should be").unwrap();
    assert!(
        Seen::default()
            .save(&dir.path().join("pult/seen.json"))
            .is_err()
    );
}
