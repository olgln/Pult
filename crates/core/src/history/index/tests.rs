use super::cache::CACHE_VERSION;
use super::*;
use crate::history::transcript::read_meta;
use crate::testing::TempDir;
use serde_json::Value;
use std::fs::{self, File, FileTimes};
use std::io::Write;
use std::os::unix::fs::PermissionsExt;
use std::time::{Duration, SystemTime};

const BASIC: &str = include_str!("../../../tests/fixtures/transcripts/basic.jsonl");
const RENAMED: &str = include_str!("../../../tests/fixtures/transcripts/renamed.jsonl");
const MESSY: &str = include_str!("../../../tests/fixtures/transcripts/messy.jsonl");
const CONTINUED: &str = include_str!("../../../tests/fixtures/transcripts/continued.jsonl");

const PROJECT: &str = "-home-dev-acme-api";
const ID_A: &str = "3f6c2b1e-8d4a-4c7e-9b2f-1a5d6e7c8b90";
const ID_B: &str = "7a1e9c3d-2b5f-4e8a-8c6d-0f1b2a3c4d5e";
const ID_C: &str = "c4d5e6f7-0a1b-4c2d-9e3f-5a6b7c8d9e0f";

/// A scratch folder holding a projects folder and a cache file, removed when dropped.
struct Scratch(TempDir);

impl Scratch {
    fn new() -> Self {
        Scratch(TempDir::new("index"))
    }

    fn path(&self) -> &Path {
        self.0.path()
    }

    fn projects(&self) -> PathBuf {
        self.path().join("projects")
    }

    fn cache(&self) -> PathBuf {
        self.path().join("index.json")
    }

    /// Writes `<projects>/<project>/<rel>` and returns its path.
    fn put(&self, project: &str, rel: &str, text: &str) -> PathBuf {
        let path = self.projects().join(project).join(rel);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, text).unwrap();
        path
    }
}

fn file(id: &str) -> String {
    format!("{id}.jsonl")
}

fn read(text: &str) -> TranscriptMeta {
    read_meta(text.as_bytes()).unwrap()
}

fn refresh(index: &mut Index, dir: &Scratch) -> RefreshStats {
    index.refresh(&dir.projects()).unwrap()
}

fn set_mtime(path: &Path, secs: u64) {
    let time = SystemTime::UNIX_EPOCH + Duration::from_secs(secs);
    let file = File::options().write(true).open(path).unwrap();
    file.set_times(FileTimes::new().set_modified(time)).unwrap();
}

fn chmod(path: &Path, mode: u32) {
    fs::set_permissions(path, fs::Permissions::from_mode(mode)).unwrap();
}

fn ids(index: &Index) -> Vec<&str> {
    index
        .sessions()
        .iter()
        .map(|s| s.session_id.as_str())
        .collect()
}

#[test]
fn finds_only_session_files_directly_in_project_folders() {
    let dir = Scratch::new();
    let path = dir.put(PROJECT, &file(ID_A), BASIC);
    dir.put(PROJECT, &format!("{ID_A}/subagents/agent-1.jsonl"), RENAMED);
    dir.put(PROJECT, "notes.txt", "hello");
    dir.put(PROJECT, "settings.json", "{}");
    dir.put(PROJECT, "jsonl", "{}");
    fs::create_dir_all(dir.projects().join(PROJECT).join("folder.jsonl")).unwrap();
    fs::write(dir.projects().join("stray.jsonl"), BASIC).unwrap();

    let mut index = Index::default();
    let stats = refresh(&mut index, &dir);
    assert_eq!(
        stats,
        RefreshStats {
            added: 1,
            ..RefreshStats::default()
        }
    );
    assert_eq!(index.sessions().len(), 1, "{:?}", index.sessions());
    let session = &index.sessions()[0];
    assert_eq!(session.session_id, ID_A);
    assert_eq!(session.project_dir, PROJECT);
    assert_eq!(session.path, path);
    assert_eq!(session.size, BASIC.len() as u64);
    assert!(session.mtime_ms > 0);
    assert_eq!(session.meta, read(BASIC));
}

#[test]
fn unchanged_file_is_not_opened_again() {
    let dir = Scratch::new();
    let path = dir.put(PROJECT, &file(ID_A), BASIC);
    set_mtime(&path, 1_773_480_000);
    let mut index = Index::default();
    refresh(&mut index, &dir);
    let before = index.clone();

    // Same size and time, different content: the cached facts must stay.
    fs::write(&path, " ".repeat(BASIC.len())).unwrap();
    set_mtime(&path, 1_773_480_000);
    let stats = refresh(&mut index, &dir);
    assert_eq!(stats.unchanged, 1);
    assert_eq!(index, before);

    // Unreadable but unchanged: still not opened, so still listed.
    chmod(&path, 0o000);
    let stats = refresh(&mut index, &dir);
    chmod(&path, 0o644);
    assert_eq!(stats.unchanged, 1);
    assert_eq!(index, before);
}

#[test]
fn appended_lines_are_read_alone_and_merged() {
    let dir = Scratch::new();
    let lines: Vec<&str> = BASIC.lines().collect();
    let cut = lines.len() / 2;
    let head = lines[..cut].join("\n") + "\n";
    let tail = lines[cut..].join("\n") + "\n";
    let path = dir.put(PROJECT, &file(ID_A), &head);
    let mut index = Index::default();
    refresh(&mut index, &dir);
    assert_eq!(index.sessions()[0].meta, read(&head));

    // Blank out the head (same size, newlines kept), then append: a whole re-read would
    // lose the first prompt, so keeping it proves only the tail was read.
    let blanked: String = head
        .chars()
        .map(|c| if c == '\n' { c } else { ' ' })
        .collect();
    fs::write(&path, blanked + &tail).unwrap();
    set_mtime(&path, 1_773_490_000);
    let stats = refresh(&mut index, &dir);
    assert_eq!(
        stats,
        RefreshStats {
            appended: 1,
            ..RefreshStats::default()
        }
    );
    let session = &index.sessions()[0];
    assert_eq!(session.meta, read(BASIC));
    assert!(session.meta.first_prompt.is_some());
    assert_eq!(session.size, BASIC.len() as u64);
}

#[test]
fn cached_part_ending_mid_line_is_read_again() {
    let dir = Scratch::new();
    let split = BASIC.len() - 10;
    let path = dir.put(PROJECT, &file(ID_A), &BASIC[..split]);
    let mut index = Index::default();
    refresh(&mut index, &dir);
    let records = index.sessions()[0].meta.records;

    let mut out = File::options().append(true).open(&path).unwrap();
    out.write_all(&BASIC.as_bytes()[split..]).unwrap();
    drop(out);
    let stats = refresh(&mut index, &dir);
    assert_eq!(stats.reread, 1);
    assert_eq!(index.sessions()[0].meta, read(BASIC));
    assert_eq!(index.sessions()[0].meta.records, records + 1);
}

#[test]
fn complete_last_line_without_newline_is_not_counted_twice() {
    let dir = Scratch::new();
    let text = BASIC.trim_end();
    let path = dir.put(PROJECT, &file(ID_A), text);
    let mut index = Index::default();
    refresh(&mut index, &dir);
    let line = "\n{\"type\":\"ai-title\",\"aiTitle\":\"Later title\"}\n";
    fs::write(&path, format!("{text}{line}")).unwrap();
    let stats = refresh(&mut index, &dir);
    assert_eq!(stats.reread, 1);
    let meta = &index.sessions()[0].meta;
    assert_eq!(meta.records, read(BASIC).records + 1);
    assert_eq!(meta.ai_title.as_deref(), Some("Later title"));
}

#[test]
fn shrunk_rewritten_or_formerly_empty_files_are_read_again() {
    let dir = Scratch::new();
    let path = dir.put(PROJECT, &file(ID_A), BASIC);
    let empty = dir.put(PROJECT, &file(ID_B), "");
    let mut index = Index::default();
    refresh(&mut index, &dir);

    fs::write(&path, RENAMED).unwrap();
    fs::write(&empty, MESSY).unwrap();
    let stats = refresh(&mut index, &dir);
    assert_eq!(stats.reread, 2);
    let meta = |index: &Index, id: &str| {
        let found = index.sessions().iter().find(|s| s.session_id == id);
        found.unwrap().meta.clone()
    };
    assert_eq!(meta(&index, ID_A), read(RENAMED));
    assert_eq!(meta(&index, ID_B), read(MESSY));

    // Same size, new time: read again.
    fs::write(&path, " ".repeat(RENAMED.len())).unwrap();
    set_mtime(&path, 1_773_500_000);
    let stats = refresh(&mut index, &dir);
    assert_eq!(stats.reread, 1);
    assert_eq!(meta(&index, ID_A), TranscriptMeta::default());
}

#[test]
fn deleted_files_are_dropped() {
    let dir = Scratch::new();
    let path = dir.put(PROJECT, &file(ID_A), BASIC);
    dir.put(PROJECT, &file(ID_B), RENAMED);
    let mut index = Index::default();
    refresh(&mut index, &dir);
    fs::remove_file(&path).unwrap();
    let stats = refresh(&mut index, &dir);
    assert_eq!(
        stats,
        RefreshStats {
            unchanged: 1,
            removed: 1,
            ..RefreshStats::default()
        }
    );
    assert_eq!(ids(&index), [ID_B]);
}

#[test]
fn unreadable_files_and_folders_are_skipped() {
    let dir = Scratch::new();
    let locked = dir.put(PROJECT, &file(ID_A), BASIC);
    dir.put(PROJECT, &file(ID_B), RENAMED);
    dir.put("-home-dev-acme-web", &file(ID_C), MESSY);
    let locked_dir = dir.projects().join("-home-dev-acme-web");
    chmod(&locked, 0o000);
    chmod(&locked_dir, 0o000);
    let mut index = Index::default();
    let stats = refresh(&mut index, &dir);
    chmod(&locked_dir, 0o755);
    assert_eq!(stats.added, 1);
    assert_eq!(stats.skipped, 2, "the locked file and the locked folder");
    assert_eq!(ids(&index), [ID_B]);

    // A cached file that grew, or changed otherwise, and became unreadable is skipped too.
    chmod(&locked, 0o644);
    refresh(&mut index, &dir);
    assert_eq!(index.sessions().len(), 3);
    fs::write(&locked, format!("{BASIC}{RENAMED}")).unwrap();
    chmod(&locked, 0o000);
    let stats = refresh(&mut index, &dir);
    assert_eq!((stats.skipped, stats.removed), (1, 0));
    chmod(&locked, 0o644);
    refresh(&mut index, &dir);
    fs::write(&locked, "{}\n").unwrap();
    chmod(&locked, 0o000);
    let stats = refresh(&mut index, &dir);
    chmod(&locked, 0o644);
    assert_eq!(stats.skipped, 1);
    assert_eq!(ids(&index), [ID_B, ID_C]);
}

#[test]
fn a_project_folder_that_cannot_be_listed_counts_as_skipped() {
    let dir = Scratch::new();
    dir.put(PROJECT, &file(ID_A), BASIC);
    dir.put("-home-dev-acme-web", &file(ID_B), RENAMED);
    dir.put("", "notes.txt", "not a project folder");
    let locked = dir.projects().join("-home-dev-acme-web");
    let mut index = Index::default();
    assert_eq!(
        refresh(&mut index, &dir).skipped,
        0,
        "a stray file is ignored"
    );
    assert_eq!(index.sessions().len(), 2);

    chmod(&locked, 0o000);
    let stats = refresh(&mut index, &dir);
    chmod(&locked, 0o755);
    assert_eq!((stats.unchanged, stats.removed, stats.skipped), (1, 1, 1));
    assert_eq!(ids(&index), [ID_A]);
}

#[test]
fn sessions_are_ordered() {
    let dir = Scratch::new();
    let at = |ts: &str| format!("{{\"type\":\"x\",\"timestamp\":\"{ts}\"}}\n");
    dir.put(
        "-home-dev-acme-web",
        &file(ID_A),
        &at("2026-01-01T00:00:00Z"),
    );
    dir.put(PROJECT, &file(ID_C), &at("2026-02-01T00:00:00Z"));
    dir.put(PROJECT, &file(ID_B), &at("2026-03-01T00:00:00Z"));
    dir.put(PROJECT, &file(ID_A), &at("2026-02-01T00:00:00Z"));
    dir.put(PROJECT, "00000000-0000-4000-8000-000000000000.jsonl", "");
    let mut index = Index::default();
    refresh(&mut index, &dir);
    let order: Vec<(&str, &str)> = index
        .sessions()
        .iter()
        .map(|s| (s.project_dir.as_str(), s.session_id.as_str()))
        .collect();
    assert_eq!(
        order,
        [
            (PROJECT, ID_B),
            (PROJECT, ID_A),
            (PROJECT, ID_C),
            (PROJECT, "00000000-0000-4000-8000-000000000000"),
            ("-home-dev-acme-web", ID_A),
        ]
    );
}

#[test]
fn empty_missing_and_broken_folders() {
    let dir = Scratch::new();
    let mut index = Index::default();
    assert_eq!(refresh(&mut index, &dir), RefreshStats::default());
    assert!(index.sessions().is_empty());

    fs::create_dir_all(dir.projects()).unwrap();
    assert_eq!(refresh(&mut index, &dir), RefreshStats::default());

    dir.put(PROJECT, &file(ID_A), BASIC);
    refresh(&mut index, &dir);
    // Not a folder: an error, and the index is kept.
    let not_a_folder = dir.put(PROJECT, "notes.txt", "x");
    assert!(index.refresh(&not_a_folder).is_err());
    assert_eq!(ids(&index), [ID_A]);

    fs::remove_dir_all(dir.projects()).unwrap();
    let stats = refresh(&mut index, &dir);
    assert_eq!(stats.removed, 1);
    assert!(index.sessions().is_empty());
}

#[test]
fn save_and_load_round_trip() {
    let dir = Scratch::new();
    dir.put(PROJECT, &file(ID_A), BASIC);
    dir.put(PROJECT, &file(ID_B), RENAMED);
    dir.put("-home-dev-acme-web", &file(ID_C), MESSY);
    let mut index = Index::default();
    refresh(&mut index, &dir);
    index.save(&dir.cache()).unwrap();
    // Saving again replaces the file.
    index.save(&dir.cache()).unwrap();

    let leftovers: Vec<_> = fs::read_dir(dir.path())
        .unwrap()
        .map(|e| e.unwrap().file_name())
        .filter(|name| name.to_string_lossy().ends_with(".tmp"))
        .collect();
    assert!(leftovers.is_empty(), "{leftovers:?}");
    let cache: Value = serde_json::from_slice(&fs::read(dir.cache()).unwrap()).unwrap();
    assert_eq!(cache["version"], CACHE_VERSION);

    let mut loaded = Index::load(&dir.cache());
    assert_eq!(loaded, index);
    let stats = refresh(&mut loaded, &dir);
    assert_eq!(stats.unchanged, 3);
    assert_eq!(loaded, index);
}

#[test]
fn save_failure_leaves_no_temporary_file() {
    let dir = Scratch::new();
    let index = Index::default();
    assert!(
        index
            .save(&dir.path().join("missing").join("index.json"))
            .is_err()
    );
    // The target is a non-empty folder: writing works, the rename fails.
    let target = dir.path().join("taken");
    fs::create_dir_all(target.join("inside")).unwrap();
    assert!(index.save(&target).is_err());
    let names: Vec<_> = fs::read_dir(dir.path()).unwrap().collect();
    assert_eq!(names.len(), 1);
}

#[test]
fn bad_caches_load_empty() {
    let dir = Scratch::new();
    assert_eq!(Index::load(&dir.cache()), Index::default());
    let other_version = format!("{{\"version\":{},\"sessions\":[]}}", CACHE_VERSION + 1);
    for text in [
        "",
        "not json",
        "{\"version\":1,\"sessions\":",
        "[1,2]",
        "{\"sessions\":[]}",
        "{\"version\":\"1\",\"sessions\":[]}",
        &other_version,
        "{\"version\":1,\"sessions\":[{\"session_id\":7}]}",
    ] {
        fs::write(dir.cache(), text).unwrap();
        assert_eq!(Index::load(&dir.cache()), Index::default(), "{text}");
    }
    assert_eq!(Index::load(dir.path()), Index::default());
}

#[test]
fn a_transcript_name_is_an_id_dot_jsonl() {
    use std::ffi::OsStr;
    use std::os::unix::ffi::OsStrExt;
    assert_eq!(transcript_id(Path::new("abc.jsonl")), Some("abc"));
    assert_eq!(transcript_id(Path::new("/p/x/a.b.jsonl")), Some("a.b"));
    for other in [".jsonl", "jsonl", "abc.json", "abc.JSONL", "abc.jsonl.bak"] {
        assert_eq!(transcript_id(Path::new(other)), None, "{other}");
    }
    let odd = Path::new(OsStr::from_bytes(b"a\xff.jsonl"));
    assert_eq!(transcript_id(odd), None);
}

#[test]
fn a_cache_from_an_older_version_is_read_again() {
    // Each older version, with the facts it did not write yet.
    let older: [(u64, &[&str]); 3] = [
        (1, &["messages", "continued_in", "continued_at"]),
        (2, &["continued_in", "continued_at"]),
        (3, &["continued_at"]),
    ];
    for (version, missing) in older {
        let dir = Scratch::new();
        dir.put(PROJECT, &file(ID_A), CONTINUED);
        let mut index = Index::default();
        refresh(&mut index, &dir);
        index.save(&dir.cache()).unwrap();
        let mut old: Value = serde_json::from_slice(&fs::read(dir.cache()).unwrap()).unwrap();
        old["version"] = version.into();
        for session in old["sessions"].as_array_mut().unwrap() {
            let meta = session["meta"].as_object_mut().unwrap();
            for field in missing {
                meta.remove(*field);
            }
        }
        fs::write(dir.cache(), old.to_string()).unwrap();

        let mut loaded = Index::load(&dir.cache());
        assert_eq!(loaded, Index::default(), "version {version}");
        let stats = refresh(&mut loaded, &dir);
        assert_eq!(stats.added, 1);
        assert_eq!(loaded.sessions()[0].meta, read(CONTINUED));
    }
    assert!(read(CONTINUED).messages > 0);
    assert!(read(CONTINUED).continued_in.is_some());
    assert!(read(CONTINUED).continued_at.is_some());
}
