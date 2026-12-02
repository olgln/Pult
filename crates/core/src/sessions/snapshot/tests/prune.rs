//! `cleanup` and the labels file in a fake home: labels of gone conversations are dropped,
//! those any source still knows are kept, and nothing is touched unless the history index
//! was refreshed cleanly.

use std::os::unix::fs::PermissionsExt;
use std::time::Duration;

use super::*;
use crate::hooks::state::HookStatus;
use crate::testing::{FakeHome, PROJECT_DIR, hook_record, registry_entry};

const IN_HISTORY: &str = "11111111-0000-4000-8000-000000000001";
const IN_REGISTRY: &str = "22222222-0000-4000-8000-000000000002";
const IN_HOOKS: &str = "33333333-0000-4000-8000-000000000003";
const IN_JOBS: &str = "44444444-0000-4000-8000-000000000004";
const GONE: &str = "55555555-0000-4000-8000-000000000005";
/// `2026-03-01T09:30:00Z`.
const NOW: u64 = 1_772_357_400_000;

/// A home with a history file for [`IN_HISTORY`] and labels on `ids` (a title each, and
/// [`GONE`] also archived).
fn home(ids: &[&str]) -> FakeHome {
    let home = FakeHome::new("snapshot-prune");
    home.add_history(IN_HISTORY, &home.path().join("project"));
    let mut labels = Labels::default();
    for id in ids {
        labels.rename(id, "Mine");
    }
    labels.set_archived(GONE, true);
    labels.save(&home.paths().labels_file).unwrap();
    home
}

/// A snapshotter whose index has been refreshed once.
fn refreshed(paths: Paths) -> Snapshotter {
    let mut snap = Snapshotter::new(paths, None);
    snap.snapshot_at(&nothing_runs(), NOW);
    snap
}

fn modified(path: &Path) -> SystemTime {
    fs::metadata(path).unwrap().modified().unwrap()
}

#[test]
fn labels_of_gone_conversations_are_dropped_and_known_ones_kept() {
    let home = home(&[IN_HISTORY, IN_REGISTRY, IN_HOOKS, IN_JOBS, GONE]);
    home.add_registry_entry(&registry_entry(4242, IN_REGISTRY));
    home.add_hook_state(&hook_record(IN_HOOKS, HookStatus::Idle, NOW));
    home.add_job(
        "c0000001",
        &serde_json::json!({"state": "working", "sessionId": IN_JOBS}),
    );
    let snap = refreshed(home.paths());
    assert_eq!(snap.cleanup(NOW), 0);

    let labels = Labels::load(&home.paths().labels_file);
    for id in [IN_HISTORY, IN_REGISTRY, IN_HOOKS, IN_JOBS] {
        assert_eq!(labels.title(id), Some("Mine"), "{id} is kept");
    }
    assert_eq!(labels.title(GONE), None);
    assert!(!labels.is_archived(GONE));
}

#[test]
fn an_unchanged_labels_file_is_not_written_again() {
    let home = home(&[IN_HISTORY, GONE]);
    let file = home.paths().labels_file;
    let snap = refreshed(home.paths());
    snap.cleanup(NOW);
    let written = modified(&file);
    std::thread::sleep(Duration::from_millis(20));
    snap.cleanup(NOW);
    assert_eq!(modified(&file), written);
    assert_eq!(Labels::load(&file).title(IN_HISTORY), Some("Mine"));
}

/// Runs `cleanup` with `snap` and checks that the labels file is exactly as it was.
fn assert_untouched(home: &FakeHome, snap: &Snapshotter) {
    let file = home.paths().labels_file;
    let (text, written) = (fs::read_to_string(&file).unwrap(), modified(&file));
    std::thread::sleep(Duration::from_millis(20));
    snap.cleanup(NOW);
    assert_eq!(fs::read_to_string(&file).unwrap(), text);
    assert_eq!(modified(&file), written);
}

#[test]
fn nothing_is_dropped_before_a_refresh() {
    let home = home(&[GONE]);
    assert_untouched(&home, &Snapshotter::new(home.paths(), None));
}

#[test]
fn nothing_is_dropped_when_the_history_folder_cannot_be_listed() {
    let home = home(&[GONE]);
    let mut snap = refreshed(home.paths());
    let projects = home.paths().projects_dir;
    fs::rename(&projects, home.path().join("moved")).unwrap();
    fs::write(&projects, "not a folder").unwrap();
    snap.snapshot_at(&nothing_runs(), NOW);
    assert_eq!(snap.last_refresh(), None);
    assert_untouched(&home, &snap);
}

#[test]
fn nothing_is_dropped_when_the_index_is_empty() {
    let home = home(&[GONE]);
    fs::remove_dir_all(home.paths().projects_dir).unwrap();
    let snap = refreshed(home.paths());
    assert_eq!(snap.last_refresh(), Some(RefreshStats::default()));
    assert_untouched(&home, &snap);
}

#[test]
fn nothing_is_dropped_when_a_history_file_was_skipped() {
    let home = home(&[GONE]);
    let other = "66666666-0000-4000-8000-000000000006";
    home.add_history(other, &home.path().join("project"));
    let transcript = home
        .paths()
        .projects_dir
        .join(PROJECT_DIR)
        .join(format!("{other}.jsonl"));
    fs::set_permissions(&transcript, fs::Permissions::from_mode(0o000)).unwrap();
    let snap = refreshed(home.paths());
    fs::set_permissions(&transcript, fs::Permissions::from_mode(0o600)).unwrap();
    assert_eq!(snap.last_refresh().map(|stats| stats.skipped), Some(1));
    assert_untouched(&home, &snap);
}

#[test]
fn a_labels_file_that_cannot_be_saved_is_left_as_it_was() {
    let home = home(&[GONE]);
    let mut paths = home.paths();
    let dir = home.path().join("locked");
    paths.labels_file = dir.join("sessions.json");
    fs::create_dir_all(&dir).unwrap();
    fs::copy(home.paths().labels_file, &paths.labels_file).unwrap();
    let before = Labels::load(&paths.labels_file);
    fs::set_permissions(&dir, fs::Permissions::from_mode(0o500)).unwrap();

    let snap = refreshed(paths.clone());
    snap.cleanup(NOW);
    fs::set_permissions(&dir, fs::Permissions::from_mode(0o700)).unwrap();
    assert_eq!(Labels::load(&paths.labels_file), before);
    assert_eq!(before.title(GONE), Some("Mine"));
}

#[test]
fn nothing_is_dropped_when_a_project_folder_cannot_be_listed() {
    let other = "66666666-0000-4000-8000-000000000006";
    let home = home(&[other, GONE]);
    let locked = home.paths().projects_dir.join("-tmp-locked");
    fs::create_dir_all(&locked).unwrap();
    let source = home.paths().projects_dir.join(PROJECT_DIR);
    let text = fs::read_to_string(source.join(format!("{IN_HISTORY}.jsonl"))).unwrap();
    fs::write(locked.join(format!("{other}.jsonl")), text).unwrap();
    let mut snap = refreshed(home.paths());
    assert_eq!(snap.last_refresh().map(|stats| stats.added), Some(2));

    fs::set_permissions(&locked, fs::Permissions::from_mode(0o000)).unwrap();
    snap.snapshot_at(&nothing_runs(), NOW);
    fs::set_permissions(&locked, fs::Permissions::from_mode(0o700)).unwrap();
    assert_eq!(snap.last_refresh().map(|stats| stats.skipped), Some(1));
    assert_untouched(&home, &snap);
    assert_eq!(
        Labels::load(&home.paths().labels_file).title(other),
        Some("Mine")
    );
}
