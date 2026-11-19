//! Watching real folders in a temp home: picked up when they appear, dropped when gone.

use std::sync::mpsc;
use std::time::Duration;

use pult_core::hooks::state::HookStatus;
use pult_core::testing::hook_record;

use super::super::Wake;
use super::super::folders::FolderWatch;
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
    watch.ensure();
    assert_eq!(watch.watching(), 3);

    std::fs::write(p.registry_dir.join("9.json"), "{}").unwrap();
    assert_eq!(rx.recv_timeout(Duration::from_secs(5)), Ok(Wake::Changed));

    std::fs::remove_dir_all(&p.registry_dir).unwrap();
    watch.ensure();
    assert_eq!(watch.watching(), 2);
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
