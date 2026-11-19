use super::*;
use crate::processes::liveness::StartTime;
use crate::testing::{TempDir, fixture};
use std::cell::RefCell;

/// The entry with `pid`; panics when there is none.
pub(in crate::processes) fn entry(entries: &[RegistryEntry], pid: u32) -> &RegistryEntry {
    entries
        .iter()
        .find(|e| e.pid == pid)
        .expect("entry present")
}

#[test]
fn reads_only_pid_json_files_sorted() {
    let entries = read_dir(&fixture("registry"));
    let pids: Vec<u32> = entries.iter().map(|e| e.pid).collect();
    // 4245 is cut short and 4246 is a JSON array: both skipped.
    assert_eq!(pids, [4242, 4243, 4244, 4247]);
    for e in &entries {
        let id = e.session_id.as_deref().unwrap_or_default();
        assert!(
            !id.contains("WAS-READ"),
            "a non-registry file was read: {id}"
        );
    }
}

#[test]
fn parses_an_interactive_tmux_entry() {
    let entries = read_dir(&fixture("registry"));
    let e = entry(&entries, 4242);
    assert_eq!(e.conflicting_pid, None);
    assert_eq!(e.proc_start.as_deref(), Some("Tue Nov 14 22:13:20 2023"));
    assert_eq!(
        e.session_id.as_deref(),
        Some("00000000-0000-4000-8000-000000004242")
    );
    assert_eq!(e.cwd.as_deref(), Some("/tmp/example-project"));
    assert_eq!(e.kind, ProcessKind::Interactive);
    assert_eq!(e.status.as_deref(), Some("idle"));
    assert_eq!(e.status_updated_at, Some(1_700_000_400_000));
    assert_eq!(e.updated_at, Some(1_700_000_500_000));
    assert_eq!(e.name.as_deref(), Some("example-project"));
    assert_eq!(e.job_id, None);
    assert_eq!(
        e.tmux,
        Some(TmuxLocation {
            session: "work".into(),
            window: "@3".into(),
            pane: "%7".into(),
        })
    );
}

#[test]
fn parses_a_background_job_entry() {
    let entries = read_dir(&fixture("registry"));
    let e = entry(&entries, 4243);
    assert_eq!(e.kind, ProcessKind::Background);
    assert_eq!(e.status.as_deref(), Some("busy"));
    assert_eq!(e.job_id.as_deref(), Some("a1b2c3d4"));
    assert_eq!(e.tmux, None);
    assert_eq!(
        StartTime::parse_lstart(e.proc_start.as_deref().unwrap()),
        Some(StartTime(1_698_908_709))
    );
}

#[test]
fn unknown_values_and_wrong_types_read_as_absent() {
    let entries = read_dir(&fixture("registry"));
    let e = entry(&entries, 4244);
    assert_eq!(e.kind, ProcessKind::Other);
    assert_eq!(e.status.as_deref(), Some("thinking"));
    assert_eq!(e.tmux, None, "unparsable tmux location");
    assert_eq!(e.proc_start, None, "procStart of the wrong type");
    assert_eq!(e.updated_at, None);
    assert_eq!(e.name, None);
    assert_eq!(e.session_id, None);
    assert_eq!(
        e.conflicting_pid, None,
        "no pid field: the file name decides"
    );
}

#[test]
fn missing_kind_is_other() {
    let e = RegistryEntry::parse(1, b"{}").unwrap();
    assert_eq!(e.kind, ProcessKind::Other);
    assert_eq!(RegistryEntry::parse(1, b"\"text\""), None);
    assert_eq!(RegistryEntry::parse(1, b"not json"), None);
}

#[test]
fn a_pid_field_that_disagrees_is_recorded() {
    let entries = read_dir(&fixture("registry"));
    let e = entry(&entries, 4247);
    assert_eq!(e.conflicting_pid, Some(5000));
    let huge = RegistryEntry::parse(7, br#"{"pid": 99999999999}"#).unwrap();
    assert_eq!(
        huge.conflicting_pid, None,
        "an out-of-range pid field is ignored"
    );
    let same = RegistryEntry::parse(7, br#"{"pid": 7}"#).unwrap();
    assert_eq!(same.conflicting_pid, None);
}

#[test]
fn opens_nothing_but_pid_json_files() {
    let opened = RefCell::new(Vec::new());
    let entries = read_dir_with(&fixture("registry"), |path| {
        let name = path.file_name().unwrap().to_string_lossy().into_owned();
        assert!(!name.ends_with(".key"), "tried to open a key file: {name}");
        opened.borrow_mut().push(name);
        read_entry_file(path)
    });
    let mut opened = opened.into_inner();
    opened.sort();
    assert_eq!(
        opened,
        [
            "4242.json",
            "4243.json",
            "4244.json",
            "4245.json",
            "4246.json",
            "4247.json"
        ]
    );
    assert_eq!(entries.len(), 4);
}

#[test]
fn file_names_are_matched_exactly() {
    let pid = |s: &str| pid_from_name(OsStr::new(s));
    assert_eq!(pid("4242.json"), Some(4242));
    assert_eq!(pid("4242.0123456789abcdef.key"), None);
    assert_eq!(pid("4242.key"), None);
    assert_eq!(pid("4242.json.bak"), None);
    assert_eq!(pid("+4242.json"), None);
    assert_eq!(pid("-1.json"), None);
    assert_eq!(pid(" 42.json"), None);
    assert_eq!(pid(".json"), None);
    assert_eq!(pid("notes.json"), None);
    assert_eq!(pid("0.json"), None);
    assert_eq!(pid("99999999999.json"), None, "does not fit a pid");
    assert_eq!(pid("4242.JSON"), None);
}

#[test]
fn an_entry_name_is_one_read_dir_reads() {
    for name in [
        "4242.json",
        "0.json",
        "99999999999.json",
        "4242.key",
        "notes.json",
    ] {
        let reads = pid_from_name(OsStr::new(name)).is_some();
        assert_eq!(is_entry_name(name), reads, "{name}");
    }
    assert!(is_entry_name("4242.json"));
    assert!(!is_entry_name("0.json"));
}

#[cfg(unix)]
#[test]
fn non_utf8_names_are_skipped() {
    use std::os::unix::ffi::OsStrExt;
    assert_eq!(pid_from_name(OsStr::from_bytes(b"42\xff.json")), None);
}

#[test]
fn missing_folder_gives_nothing() {
    assert!(read_dir(&fixture("registry").join("no-such-folder")).is_empty());
}

#[test]
fn folders_and_huge_files_named_like_entries_are_skipped() {
    let temp = TempDir::new("registry");
    let dir = temp.path();
    fs::create_dir(dir.join("4300.json")).unwrap();
    let huge = format!(
        r#"{{"pid": 4301, "name": "{}"}}"#,
        "x".repeat(MAX_FILE_BYTES as usize)
    );
    fs::write(dir.join("4301.json"), huge).unwrap();
    fs::write(dir.join("4302.json"), r#"{"pid": 4302}"#).unwrap();
    let pids: Vec<u32> = read_dir(dir).iter().map(|e| e.pid).collect();
    assert_eq!(pids, [4302]);
}

#[test]
fn tmux_locations() {
    let loc = TmuxLocation::parse("claude-1:@12.%345").unwrap();
    assert_eq!(
        (loc.session.as_str(), loc.window.as_str(), loc.pane.as_str()),
        ("claude-1", "@12", "%345")
    );
    for bad in [
        "",
        "work",
        "work:@3",
        "work:@3.",
        ":@3.%7",
        "work:3.%7",
        "work:@3.7",
        "work:@.%7",
        "work:@3.%",
        "work:@3.%7x",
        "a.b:@3.%7",
        "work:@3.%7.%8",
        "a:b:@3.%7",
    ] {
        assert_eq!(TmuxLocation::parse(bad), None, "{bad:?}");
    }
}
