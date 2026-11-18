//! Watching real folders in a temp home: picked up when they appear, dropped when gone.

use std::sync::mpsc;
use std::time::Duration;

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
    watch.ensure();
    assert_eq!(watch.watching(), 2);

    std::fs::write(p.registry_dir.join("9.json"), "{}").unwrap();
    assert_eq!(rx.recv_timeout(Duration::from_secs(5)), Ok(Wake::Changed));

    std::fs::remove_dir_all(&p.registry_dir).unwrap();
    watch.ensure();
    assert_eq!(watch.watching(), 1);
}
