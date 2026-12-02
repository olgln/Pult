use super::{SESSION, raw};
use crate::hooks::state::store::{
    ENDED_MAX_AGE_MS, STALE_MAX_AGE_MS, cleanup, read, read_dir, record, record_id, state_file,
    write,
};
use crate::hooks::state::{Env, HookState, HookStatus};
use crate::testing::{TempDir, names};
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::Path;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

const T0: u64 = 1_700_000_000_000;

/// A record of `id`, last touched at `ts`.
fn state(id: &str, ts: u64, ended: bool) -> HookState {
    HookState {
        session_id: id.into(),
        event: "Stop".into(),
        status: HookStatus::Done,
        status_since: ts,
        ts,
        tool: None,
        detail: None,
        error: None,
        cwd: Some("/work/demo".into()),
        pid: None,
        tmux_pane: None,
        subagents: 0,
        ended,
    }
}

fn env(now_ms: u64) -> Env {
    Env {
        now_ms,
        pid: Some(4242),
        tmux_pane: Some("%7".into()),
    }
}

/// Sets the modification time of the file `path` to `age` ago.
fn age_file(path: &Path, age: Duration) {
    let file = fs::File::options().write(true).open(path).unwrap();
    file.set_modified(SystemTime::now() - age).unwrap();
}

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_millis() as u64
}

#[test]
fn the_record_file_is_named_after_the_session() {
    let file = state_file(Path::new("/state"), "abc-1");
    assert_eq!(file, Path::new("/state/abc-1.json"));
}

#[test]
fn writes_and_reads_back_a_record() {
    let dir = TempDir::new("store-roundtrip");
    let s = state("abc", T0, false);
    write(dir.path(), &s).unwrap();
    assert_eq!(read(dir.path(), "abc"), Some(s.clone()));
    let file = state_file(dir.path(), "abc");
    let text = fs::read_to_string(&file).unwrap();
    assert_eq!(text, format!("{}\n", s.to_json()));
    let mode = fs::metadata(&file).unwrap().permissions().mode() & 0o7777;
    assert_eq!(mode, 0o600);
    assert_eq!(names(dir.path()), ["abc.json"]);
}

#[test]
fn write_creates_the_folder() {
    let dir = TempDir::new("store-mkdir");
    let nested = dir.path().join("pult/state");
    write(&nested, &state("abc", T0, false)).unwrap();
    assert!(read(&nested, "abc").is_some());
}

#[test]
fn write_refuses_an_unsafe_session_id() {
    let dir = TempDir::new("store-unsafe-write");
    for id in ["../escape", "a/b", "", "a.b"] {
        let err = write(dir.path(), &state(id, T0, false)).unwrap_err();
        assert_eq!(err.kind(), std::io::ErrorKind::InvalidInput, "{id:?}");
    }
    assert!(names(dir.path()).is_empty());
    assert!(
        names(dir.path().parent().unwrap())
            .iter()
            .all(|n| n != "escape.json")
    );
}

#[test]
fn write_reports_a_folder_it_cannot_create() {
    let dir = TempDir::new("store-write-fails");
    let blocker = dir.path().join("state");
    fs::write(&blocker, "a file where the folder should be").unwrap();
    assert!(write(&blocker, &state("abc", T0, false)).is_err());
}

#[test]
fn read_gives_none_for_anything_but_the_sessions_record() {
    let dir = TempDir::new("store-read");
    assert_eq!(read(dir.path(), "missing"), None);
    fs::write(state_file(dir.path(), "garbage"), "{not json").unwrap();
    assert_eq!(read(dir.path(), "garbage"), None);
    fs::write(
        state_file(dir.path(), "other"),
        state("someone-else", T0, false).to_json(),
    )
    .unwrap();
    assert_eq!(read(dir.path(), "other"), None, "the record of another id");
    fs::create_dir(state_file(dir.path(), "folder")).unwrap();
    assert_eq!(read(dir.path(), "folder"), None);
    assert_eq!(read(dir.path(), "../escape"), None);
}

#[test]
fn read_dir_of_a_missing_folder_is_empty() {
    let dir = TempDir::new("store-readdir-missing");
    assert!(read_dir(&dir.path().join("nope")).is_empty());
}

#[test]
fn read_dir_lists_only_valid_records_sorted() {
    let dir = TempDir::new("store-readdir");
    let d = dir.path();
    for id in ["zeta", "alpha", "mid_1"] {
        write(d, &state(id, T0, false)).unwrap();
    }
    let valid = state("hidden", T0, false).to_json();
    fs::write(
        d.join("other.json"),
        state("not-other", T0, false).to_json(),
    )
    .unwrap();
    fs::write(d.join("broken.json"), "[1, 2").unwrap();
    fs::write(d.join(".hidden.json.1-0.tmp"), &valid).unwrap();
    fs::write(d.join("hidden.txt"), &valid).unwrap();
    fs::create_dir(d.join("folder.json")).unwrap();
    write(&d.join("nested"), &state("nested", T0, false)).unwrap();
    let ids: Vec<String> = read_dir(d).into_iter().map(|s| s.session_id).collect();
    assert_eq!(ids, ["alpha", "mid_1", "zeta"]);
}

#[test]
fn concurrent_writes_leave_one_valid_record() {
    let dir = TempDir::new("store-threads");
    let writers: Vec<HookState> = (0..8).map(|i| state("abc", T0 + i, false)).collect();
    std::thread::scope(|scope| {
        for s in &writers {
            let d = dir.path();
            scope.spawn(move || {
                for _ in 0..25 {
                    write(d, s).unwrap();
                }
            });
        }
    });
    let stored = read(dir.path(), "abc").expect("a valid record");
    assert!(writers.contains(&stored));
    assert_eq!(names(dir.path()), ["abc.json"], "no temporary file is left");
}

#[test]
fn record_follows_a_turn_end_to_end() {
    let dir = TempDir::new("store-record");
    let d = dir.path();
    assert!(record(d, &raw("pre_tool_use"), &env(T0)).unwrap());
    let working = read(d, SESSION).unwrap();
    assert_eq!(working.status, HookStatus::Working);
    assert_eq!(working.tool.as_deref(), Some("Bash"));
    assert_eq!(working.cwd.as_deref(), Some("/work/demo"));
    assert_eq!(working.pid, Some(4242));
    assert_eq!(working.tmux_pane.as_deref(), Some("%7"));
    assert_eq!(working.ts, T0);

    assert!(record(d, &raw("stop"), &env(T0 + 10)).unwrap());
    let done = read(d, SESSION).unwrap();
    assert_eq!(done.status, HookStatus::Done);
    assert_eq!(done.status_since, T0 + 10);
    assert_eq!(done.tool, None);
    let text = fs::read_to_string(state_file(d, SESSION)).unwrap();
    assert!(!text.contains("SECRET"), "no message text is stored");

    assert!(!record(d, &raw("post_tool_use"), &env(T0 + 20)).unwrap());
    assert_eq!(
        read(d, SESSION),
        Some(done),
        "a late tool event changes nothing"
    );

    assert!(record(d, &raw("session_end"), &env(T0 + 30)).unwrap());
    assert!(read(d, SESSION).unwrap().ended);
    assert_eq!(names(d), [format!("{SESSION}.json")]);
}

#[test]
fn record_skips_unusable_input_and_events_that_change_nothing() {
    let dir = TempDir::new("store-record-skip");
    let d = dir.path();
    assert!(!record(d, "not json", &env(T0)).unwrap());
    assert!(!record(d, "{}", &env(T0)).unwrap());
    assert!(!record(d, &raw("notification_idle"), &env(T0)).unwrap());
    assert!(names(d).is_empty());
}

#[test]
fn record_refuses_a_session_id_that_is_not_a_file_name() {
    let dir = TempDir::new("store-record-unsafe");
    let d = dir.path().join("state");
    for id in ["../escape", "a/b", ".", "..", "a b", "x.json"] {
        let json = format!(r#"{{"session_id": "{id}", "hook_event_name": "Stop"}}"#);
        assert!(!record(&d, &json, &env(T0)).unwrap(), "{id:?}");
    }
    assert!(!d.exists(), "nothing was written anywhere");
    assert_eq!(names(dir.path()), Vec::<String>::new());
}

#[test]
fn record_reports_a_write_that_fails() {
    let dir = TempDir::new("store-record-fails");
    let blocker = dir.path().join("state");
    fs::write(&blocker, "a file where the folder should be").unwrap();
    assert!(record(&blocker, &raw("stop"), &env(T0)).is_err());
}

#[test]
fn cleanup_of_a_missing_folder_removes_nothing() {
    let dir = TempDir::new("store-cleanup-missing");
    assert_eq!(cleanup(&dir.path().join("nope"), T0), 0);
}

#[test]
fn cleanup_applies_each_rule_and_nothing_else() {
    let dir = TempDir::new("store-cleanup");
    let d = dir.path();
    let now = now_ms();
    let two_days = Duration::from_millis(2 * ENDED_MAX_AGE_MS);
    let put = |id: &str, ts: u64, ended: bool| write(d, &state(id, ts, ended)).unwrap();
    put("ended-old", now - ENDED_MAX_AGE_MS - 1, true);
    put("ended-at-limit", now - ENDED_MAX_AGE_MS, true);
    put("live-old", now - 2 * ENDED_MAX_AGE_MS, false);
    put("stale", now - STALE_MAX_AGE_MS - 1, false);
    put("stale-at-limit", now - STALE_MAX_AGE_MS, false);
    put("future", now + ENDED_MAX_AGE_MS, true);
    let file = |name: &str, text: &str, old: bool| {
        fs::write(d.join(name), text).unwrap();
        if old {
            age_file(&d.join(name), two_days);
        }
    };
    file(".old.json.1-0.tmp", "partial", true);
    file(".new.json.1-1.tmp", "partial", false);
    file("broken-old.json", "{", true);
    file("broken-new.json", "{", false);
    file("other.json", &state("not-other", 0, true).to_json(), true);
    file("notes.txt", "keep me", true);
    file("visible.tmp", "keep me", true);
    fs::create_dir(d.join("folder.json")).unwrap();
    write(&d.join("nested"), &state("nested", 0, true)).unwrap();

    assert_eq!(cleanup(d, now), 5);
    let expected = [
        ".new.json.1-1.tmp",
        "broken-new.json",
        "ended-at-limit.json",
        "folder.json",
        "future.json",
        "live-old.json",
        "nested",
        "notes.txt",
        "stale-at-limit.json",
        "visible.tmp",
    ];
    assert_eq!(names(d), expected);
    assert_eq!(names(&d.join("nested")), ["nested.json"], "no recursion");
    assert_eq!(cleanup(d, now), 0, "a second run finds nothing");
}

#[test]
fn cleanup_skips_files_it_cannot_remove() {
    let dir = TempDir::new("store-cleanup-locked");
    let d = dir.path().join("state");
    write(&d, &state("ended", 0, true)).unwrap();
    fs::set_permissions(&d, fs::Permissions::from_mode(0o500)).unwrap();
    let removed = cleanup(&d, T0);
    fs::set_permissions(&d, fs::Permissions::from_mode(0o700)).unwrap();
    assert_eq!(removed, 0);
    assert!(read(&d, "ended").is_some());
}

#[test]
fn a_record_name_carries_the_id_it_must_hold() {
    assert_eq!(record_id(&format!("{SESSION}.json")), Some(SESSION));
    assert_eq!(record_id("a.b.json"), Some("a.b"));
    for other in ["a.jsonl", "a.json.1-0.tmp", "a"] {
        assert_eq!(record_id(other), None, "{other}");
    }
    let file = state_file(Path::new("/state"), SESSION);
    let name = file.file_name().unwrap().to_str().unwrap();
    assert_eq!(
        record_id(name),
        Some(SESSION),
        "the name a record is written to"
    );
}
