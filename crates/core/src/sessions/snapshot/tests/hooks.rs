//! Hook records and the seen file in a fake home: they reach the rows, `mark_seen` turns a
//! Done into Idle, and `cleanup` removes old records and forgets their seen times.

use std::os::unix::fs::PermissionsExt;

use super::*;
use crate::hooks::state::{HookStatus, Seen};
use crate::sessions::RECENT_HOOK_MS;
use crate::testing::{FakeHome, hook_record, registry_entry};
use crate::time::rfc3339_ms;

const ID: &str = "11111111-0000-4000-8000-000000000001";
const OTHER: &str = "22222222-0000-4000-8000-000000000002";
const PROC_START: &str = "Tue Nov 14 22:13:20 2023";
/// `2026-03-01T09:30:00Z`.
const NOW: u64 = 1_772_357_400_000;
const DAY: u64 = 24 * 60 * 60 * 1000;

/// A home with a history file for [`ID`] and, when `claimed`, a live idle registry entry.
fn home(claimed: bool) -> FakeHome {
    let home = FakeHome::new("snapshot-hooks");
    home.add_history(ID, &home.path().join("project"));
    if claimed {
        let mut entry = registry_entry(4242, ID);
        entry["procStart"] = PROC_START.into();
        home.add_registry_entry(&entry);
    }
    home
}

fn procs() -> FakeProcesses {
    FakeProcesses::new([(4242, started_at(PROC_START))])
}

fn status_at(snap: &mut Snapshotter, now: u64) -> Session {
    row(&snap.snapshot_at(&procs(), now), ID).clone()
}

#[test]
fn a_record_gives_a_claimed_row_its_status() {
    let home = home(true);
    let mut snap = Snapshotter::new(home.paths(), None);
    assert_eq!(status_at(&mut snap, NOW).status, Status::Idle);

    let mut asking = hook_record(ID, HookStatus::NeedsYou, NOW);
    asking.tool = Some("Bash".to_string());
    asking.detail = Some("rm -rf build".to_string());
    asking.subagents = 1;
    home.add_hook_state(&asking);
    let s = status_at(&mut snap, NOW);
    assert_eq!(s.status, Status::NeedsYou);
    assert_eq!(s.since, NOW);
    assert_eq!(
        s.doing.as_ref().map(|d| d.detail.as_str()),
        Some("rm -rf build")
    );
    assert_eq!(s.subagents, 1);
    assert_eq!(s.liveness, SessionLiveness::Alive);
    assert_eq!(s.place, Some(Place::Terminal));
    assert_eq!(s.pids, [4242]);
}

#[test]
fn mark_seen_turns_done_into_idle() {
    let home = home(true);
    home.add_hook_state(&hook_record(ID, HookStatus::Done, NOW));
    let mut snap = Snapshotter::new(home.paths(), None);
    assert_eq!(status_at(&mut snap, NOW).status, Status::Done);

    assert!(snap.mark_seen(ID, NOW + 1).unwrap());
    assert_eq!(Seen::load(&home.paths().seen_file).get(ID), Some(NOW + 1));
    assert_eq!(status_at(&mut snap, NOW + 2).status, Status::Idle);
    assert!(
        !snap.mark_seen(ID, NOW).unwrap(),
        "an earlier time changes nothing"
    );
    assert!(!snap.mark_seen(ID, NOW + 1).unwrap());

    // A later turn is news again.
    home.add_hook_state(&hook_record(ID, HookStatus::Done, NOW + 5));
    assert_eq!(status_at(&mut snap, NOW + 6).status, Status::Done);
}

#[test]
fn mark_seen_reports_a_file_it_cannot_write() {
    let home = home(true);
    let mut paths = home.paths();
    let blocker = home.path().join("blocker");
    fs::write(&blocker, "file").unwrap();
    paths.seen_file = blocker.join("seen.json");
    let snap = Snapshotter::new(paths, None);
    assert!(snap.mark_seen(ID, NOW).is_err());
    assert_eq!(fs::read_to_string(&blocker).unwrap(), "file");
}

#[test]
fn a_recent_record_without_a_claim_may_be_starting() {
    let home = home(false);
    let mut snap = Snapshotter::new(home.paths(), None);
    assert_eq!(
        status_at(&mut snap, NOW).liveness,
        SessionLiveness::NotRunning
    );
    home.add_hook_state(&hook_record(ID, HookStatus::Idle, NOW));
    let s = status_at(&mut snap, NOW + 1_000);
    assert_eq!(s.liveness, SessionLiveness::Unknown);
    assert_eq!(s.status, Status::NotRunning);
    let later = status_at(&mut snap, NOW + RECENT_HOOK_MS);
    assert_eq!(later.liveness, SessionLiveness::NotRunning);
}

#[test]
fn snapshot_reads_the_system_clock() {
    let home = home(false);
    let now = rfc3339_ms("2026-01-01T00:00:00Z").unwrap();
    let mut snap = Snapshotter::new(home.paths(), None);
    // A record from long ago: the clock is past the window.
    home.add_hook_state(&hook_record(ID, HookStatus::Idle, now));
    let old = snap.snapshot(&procs());
    assert_eq!(row(&old, ID).liveness, SessionLiveness::NotRunning);
    // A record far in the future: still inside the window by the system clock.
    home.add_hook_state(&hook_record(ID, HookStatus::Idle, u64::MAX / 2));
    let fresh = snap.snapshot(&procs());
    assert_eq!(row(&fresh, ID).liveness, SessionLiveness::Unknown);
}

#[test]
fn cleanup_removes_old_records_and_forgets_their_seen_times() {
    let home = home(false);
    let fresh = hook_record(ID, HookStatus::Done, NOW - DAY);
    let mut ended = hook_record(OTHER, HookStatus::Done, NOW - 2 * DAY);
    ended.ended = true;
    home.add_hook_state(&fresh);
    home.add_hook_state(&ended);
    for id in [ID, OTHER, "33333333-0000-4000-8000-000000000003"] {
        home.set_seen(id, NOW - DAY);
    }
    let snap = Snapshotter::new(home.paths(), None);
    assert_eq!(snap.cleanup(NOW), 1);

    let paths = home.paths();
    assert!(store::read(&paths.state_dir, ID).is_some());
    assert!(store::read(&paths.state_dir, OTHER).is_none());
    let seen = Seen::load(&paths.seen_file);
    let mut kept = Seen::default();
    kept.mark(ID, NOW - DAY);
    assert_eq!(seen, kept);

    // Nothing left to do: the seen file is not written again.
    let written = fs::metadata(&paths.seen_file).unwrap().modified().unwrap();
    assert_eq!(snap.cleanup(NOW), 0);
    assert_eq!(
        fs::metadata(&paths.seen_file).unwrap().modified().unwrap(),
        written
    );
}

#[test]
fn cleanup_survives_a_seen_file_it_cannot_save() {
    let home = home(false);
    let mut paths = home.paths();
    let dir = home.path().join("locked");
    paths.seen_file = dir.join("seen.json");
    let mut seen = Seen::default();
    seen.mark(OTHER, NOW);
    seen.save(&paths.seen_file).unwrap();
    fs::set_permissions(&dir, fs::Permissions::from_mode(0o500)).unwrap();

    let snap = Snapshotter::new(paths.clone(), None);
    let removed = snap.cleanup(NOW);
    fs::set_permissions(&dir, fs::Permissions::from_mode(0o700)).unwrap();
    assert_eq!(removed, 0);
    assert_eq!(Seen::load(&paths.seen_file), seen, "left as it was");
}
