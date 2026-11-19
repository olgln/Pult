//! Which paths and events can change the list.

use std::path::{Path, PathBuf};

use notify::event::{AccessKind, CreateKind, Flag, ModifyKind, RenameMode};
use notify::{Event, EventKind};
use pult_core::sessions::Paths;

use super::super::filter::Filter;
use crate::test_support::TempHome;

/// The filter for a home that does not exist, and the watched folder `folder` picks.
fn filter_and(folder: fn(Paths) -> PathBuf) -> (Filter, PathBuf) {
    let paths = Paths::from_home(Path::new("/nonexistent/home"));
    (Filter::new(&paths), folder(paths))
}

#[test]
fn registry_names_are_the_ones_the_core_reads() {
    let (f, reg) = filter_and(|p| p.registry_dir);
    for good in ["1.json", "4242.json"] {
        assert!(f.is_relevant(&reg.join(good)), "{good}");
    }
    for bad in [
        ".json",
        "+4250.json",
        "notes.json",
        "4249.json.bak",
        "4242.0123456789abcdef.key",
        "4242.jsonl",
        "4242",
        // The core never reads pid 0 or a pid beyond `u32`, so they trigger nothing.
        "0.json",
        "4294967296.json",
    ] {
        assert!(!f.is_relevant(&reg.join(bad)), "{bad}");
    }
}

#[test]
fn record_names_are_visible_dot_json() {
    let (f, state) = filter_and(|p| p.state_dir);
    for good in [
        "00000000-0000-4000-8000-000000000001.json",
        "a.json",
        "a.b.json",
    ] {
        assert!(f.is_relevant(&state.join(good)), "{good}");
    }
    for bad in [
        ".json",
        ".hidden.json",
        ".a.json.4242-0.tmp",
        "a.json.4242-0.tmp",
        "a.jsonl",
        "a",
    ] {
        assert!(!f.is_relevant(&state.join(bad)), "{bad}");
    }
}

#[test]
fn the_filter_keeps_hook_records_directly_in_the_state_folder() {
    let home = Path::new("/nonexistent/home");
    let f = Filter::new(&Paths::from_home(home));
    let state = home.join(".pult/state");
    assert!(f.is_relevant(&state.join("abc.json")));
    for irrelevant in [
        state.clone(),
        state.join(".abc.json.4242-0.tmp"),
        state.join("sub/abc.json"),
        state.join("abc.jsonl"),
        home.join(".pult/seen.json"),
        home.join(".pult/abc.json"),
    ] {
        assert!(!f.is_relevant(&irrelevant), "{}", irrelevant.display());
    }
}

#[test]
fn the_filter_keeps_only_job_states_in_job_folders() {
    let (f, jobs) = filter_and(|p| p.jobs_dir);
    assert!(f.is_relevant(&jobs.join("a1b2c3d4/state.json")));
    for irrelevant in [
        jobs.clone(),
        jobs.join("a1b2c3d4"),
        jobs.join("state.json"),
        jobs.join("pins.json"),
        jobs.join("a1b2c3d4/timeline.jsonl"),
        jobs.join("a1b2c3d4/tmp/state.json"),
        jobs.join("a1b2c3d4/state.json.tmp"),
    ] {
        assert!(!f.is_relevant(&irrelevant), "{}", irrelevant.display());
    }
}

#[test]
fn a_rename_from_a_temp_file_counts_for_its_final_path() {
    let home = Path::new("/nonexistent/home");
    let f = Filter::new(&Paths::from_home(home));
    let state = home.join(".pult/state");
    let temp = state.join(".abc.json.4242-0.tmp");
    let rename = EventKind::Modify(ModifyKind::Name(RenameMode::Both));
    let event = Event::new(rename)
        .add_path(temp.clone())
        .add_path(state.join("abc.json"));
    assert!(f.accepts(&event));
    assert!(!f.accepts(&Event::new(rename).add_path(temp.clone())));
    assert!(!f.accepts(&Event::new(EventKind::Create(CreateKind::File)).add_path(temp)));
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
    std::fs::create_dir_all(&p.state_dir).unwrap();
    let f = Filter::new(&p);
    let real = p.registry_dir.canonicalize().unwrap();
    assert!(f.is_relevant(&real.join("7.json")));
    assert!(f.is_relevant(&p.registry_dir.join("7.json")));
    let real_state = p.state_dir.canonicalize().unwrap();
    assert!(f.is_relevant(&real_state.join("abc.json")));
    assert!(!f.is_relevant(&real_state.join(".abc.json.1-0.tmp")));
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
