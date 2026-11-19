//! Watching real folders in a temp home: picked up when they appear, dropped when gone; which
//! files in the jobs folder wake the loop.

use std::sync::mpsc;
use std::time::Duration;

use pult_core::hooks::state::HookStatus;
use pult_core::testing::hook_record;

use super::super::Wake;
use super::super::folders::{FOLDERS, FolderWatch};
use crate::test_support::TempHome;

#[test]
fn missing_folders_are_picked_up_later_and_dropped_when_gone() {
    let home = TempHome::empty();
    let p = home.paths();
    let (tx, rx) = mpsc::channel();
    let mut watch = FolderWatch::new(&p, tx);
    assert_eq!(watch.watching(), 0);

    std::fs::create_dir_all(&p.registry_dir).unwrap();
    watch.ensure();
    assert_eq!(watch.watching(), 1);
    std::fs::create_dir_all(&p.projects_dir).unwrap();
    watch.ensure();
    assert_eq!(watch.watching(), 2);
    std::fs::create_dir_all(&p.state_dir).unwrap();
    watch.ensure();
    assert_eq!(watch.watching(), 3);
    std::fs::create_dir_all(&p.jobs_dir).unwrap();
    watch.ensure();
    assert_eq!(watch.watching(), FOLDERS);
    watch.ensure();
    assert_eq!(watch.watching(), FOLDERS);

    std::fs::write(p.registry_dir.join("9.json"), "{}").unwrap();
    assert_eq!(rx.recv_timeout(Duration::from_secs(5)), Ok(Wake::Changed));

    std::fs::remove_dir_all(&p.registry_dir).unwrap();
    watch.ensure();
    assert_eq!(watch.watching(), FOLDERS - 1);
}

#[test]
fn a_jobs_folder_wakes_the_loop_for_job_states_only() {
    let home = TempHome::empty();
    let p = home.paths();
    std::fs::create_dir_all(p.jobs_dir.join("a1b2c3d4/tmp")).unwrap();
    let (tx, rx) = mpsc::channel();
    let mut watch = FolderWatch::new(&p, tx);
    assert_eq!(watch.watching(), 1);
    watch.ensure();
    assert_eq!(watch.watching(), 1);

    // The job's timeline, its scratch files and plain files beside the folders change nothing.
    let job = p.jobs_dir.join("a1b2c3d4");
    std::fs::write(job.join("timeline.jsonl"), "{}\n").unwrap();
    std::fs::write(job.join("tmp/scratch.txt"), "synthetic").unwrap();
    std::fs::write(p.jobs_dir.join("pins.json"), "{}").unwrap();
    let quiet = rx.recv_timeout(Duration::from_millis(300));
    assert!(quiet.is_err(), "{quiet:?}");

    home.add_job("a1b2c3d4", &serde_json::json!({"state": "working"}));
    assert_eq!(rx.recv_timeout(Duration::from_secs(5)), Ok(Wake::Changed));
}

#[test]
fn a_state_folder_created_later_wakes_the_loop_for_records_only() {
    let home = TempHome::empty();
    let p = home.paths();
    let (tx, rx) = mpsc::channel();
    let mut watch = FolderWatch::new(&p, tx);
    assert_eq!(watch.watching(), 0);

    std::fs::create_dir_all(&p.state_dir).unwrap();
    watch.ensure();
    assert_eq!(watch.watching(), 1);

    // A hidden temporary file alone is not a record.
    std::fs::write(p.state_dir.join(".abc.json.1-0.tmp"), "{}").unwrap();
    let quiet = rx.recv_timeout(Duration::from_millis(300));
    assert!(quiet.is_err(), "{quiet:?}");

    // A record written as the hooks write it: through a temporary file and a rename.
    let id = "00000000-0000-4000-8000-0000000000c1";
    home.add_hook_state(&hook_record(id, HookStatus::Working, 1_000));
    assert_eq!(rx.recv_timeout(Duration::from_secs(5)), Ok(Wake::Changed));
}
