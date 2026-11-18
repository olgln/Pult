//! Which paths and events can change the list.

use std::path::{Path, PathBuf};

use notify::event::{AccessKind, CreateKind, Flag, ModifyKind};
use notify::{Event, EventKind};
use pult_core::sessions::Paths;

use super::super::filter::{Filter, is_registry_name};
use crate::test_support::TempHome;

#[test]
fn registry_names_are_digits_dot_json() {
    for good in ["1.json", "4242.json"] {
        assert!(is_registry_name(good), "{good}");
    }
    for bad in [
        ".json",
        "+4250.json",
        "notes.json",
        "4249.json.bak",
        "4242.0123456789abcdef.key",
        "4242.jsonl",
        "4242",
    ] {
        assert!(!is_registry_name(bad), "{bad}");
    }
}

#[test]
fn the_filter_keeps_registry_entries_and_top_level_transcripts() {
    let home = Path::new("/nonexistent/home");
    let f = Filter::new(&Paths::from_home(home));
    let reg = home.join(".claude/sessions");
    let proj = home.join(".claude/projects");
    assert!(f.is_relevant(&reg.join("4242.json")));
    assert!(f.is_relevant(&proj.join("-tmp-example/abc.jsonl")));

    for irrelevant in [
        reg.clone(),
        reg.join("4242.0123456789abcdef.key"),
        reg.join("notes.json"),
        reg.join("sub/4242.json"),
        proj.clone(),
        proj.join("-tmp-example"),
        proj.join("abc.jsonl"),
        proj.join("-tmp-example/.jsonl"),
        proj.join("-tmp-example/abc.json"),
        proj.join("-tmp-example/abc/subagents/agent-1.jsonl"),
        proj.join("-tmp-example/../x/abc.jsonl"),
        home.join(".claude/settings.json"),
        home.join(".pult/cache/index.json"),
        PathBuf::from("/elsewhere/4242.json"),
    ] {
        assert!(!f.is_relevant(&irrelevant), "{}", irrelevant.display());
    }
}

#[test]
fn the_filter_matches_real_paths_of_existing_folders() {
    let home = TempHome::empty();
    let p = home.paths();
    std::fs::create_dir_all(&p.registry_dir).unwrap();
    let f = Filter::new(&p);
    let real = p.registry_dir.canonicalize().unwrap();
    assert!(f.is_relevant(&real.join("7.json")));
    assert!(f.is_relevant(&p.registry_dir.join("7.json")));
}

#[test]
fn events_are_judged_by_kind_and_paths() {
    let home = Path::new("/nonexistent/home");
    let f = Filter::new(&Paths::from_home(home));
    let entry = home.join(".claude/sessions/4242.json");
    let key = home.join(".claude/sessions/4242.abc.key");
    let event = |kind| Event::new(kind);

    assert!(f.accepts(&event(EventKind::Create(CreateKind::File)).add_path(entry.clone())));
    assert!(
        f.accepts(
            &event(EventKind::Modify(ModifyKind::Any))
                .add_path(key.clone())
                .add_path(entry.clone())
        )
    );
    assert!(!f.accepts(&event(EventKind::Modify(ModifyKind::Any)).add_path(key.clone())));
    assert!(!f.accepts(&event(EventKind::Access(AccessKind::Any)).add_path(entry)));
    assert!(!f.accepts(&event(EventKind::Any)));
    assert!(f.accepts(&event(EventKind::Other).set_flag(Flag::Rescan)));
}
