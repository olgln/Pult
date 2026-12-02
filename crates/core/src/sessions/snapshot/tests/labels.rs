//! The labels file in a fake home: a title given in Pult wins over Claude Code's custom
//! title, the archive reaches the rows, and `rename` / `set_archived` write only on change.

use std::io;
use std::time::Duration;

use super::*;

fn labels_file(home: &Home) -> PathBuf {
    home.paths().labels_file
}

fn modified(path: &Path) -> SystemTime {
    fs::metadata(path).unwrap().modified().unwrap()
}

#[test]
fn a_title_given_in_pult_wins_and_persists() {
    let home = Home::with_fixtures();
    let mut snap = Snapshotter::new(home.paths(), None);
    let before = snap.snapshot(&running());
    assert_eq!(row(&before, ID_RENAMED).title, "acme billing export");
    assert!(before.iter().all(|s| !s.archived));

    snap.rename(ID_RENAMED, "  Billing\n export, mine ")
        .unwrap();
    let labels = Labels::load(&labels_file(&home));
    assert_eq!(labels.title(ID_RENAMED), Some("Billing export, mine"));
    let after = snap.snapshot(&running());
    assert_eq!(row(&after, ID_RENAMED).title, "Billing export, mine");
    // A new run reads the same file.
    let next = Snapshotter::new(home.paths(), None).snapshot(&running());
    assert_eq!(row(&next, ID_RENAMED).title, "Billing export, mine");

    // A blank title gives the conversation its own title back.
    snap.rename(ID_RENAMED, " ").unwrap();
    assert_eq!(
        row(&snap.snapshot(&running()), ID_RENAMED).title,
        "acme billing export"
    );
}

#[test]
fn set_archived_reaches_the_rows() {
    let home = Home::with_fixtures();
    let mut snap = Snapshotter::new(home.paths(), None);
    snap.set_archived(ID_MESSY, true).unwrap();
    let sessions = snap.snapshot(&running());
    assert!(row(&sessions, ID_MESSY).archived);
    assert!(!row(&sessions, ID_RENAMED).archived);

    snap.set_archived(ID_MESSY, false).unwrap();
    assert!(!row(&snap.snapshot(&running()), ID_MESSY).archived);
}

#[test]
fn an_unchanged_label_is_not_written_again() {
    let home = Home::empty();
    let snap = Snapshotter::new(home.paths(), None);
    let file = labels_file(&home);
    snap.set_archived(ID_MESSY, false).unwrap();
    assert!(!file.exists(), "nothing changed, nothing written");

    snap.rename(ID_MESSY, "Mine").unwrap();
    snap.set_archived(ID_MESSY, true).unwrap();
    let written = modified(&file);
    std::thread::sleep(Duration::from_millis(20));
    snap.rename(ID_MESSY, " Mine ").unwrap();
    snap.set_archived(ID_MESSY, true).unwrap();
    assert_eq!(modified(&file), written);
}

#[test]
fn a_refused_id_is_an_error_and_writes_nothing() {
    let home = Home::empty();
    let snap = Snapshotter::new(home.paths(), None);
    let err = snap.rename("../escape", "Title").unwrap_err();
    assert_eq!(err.kind(), io::ErrorKind::InvalidInput);
    let err = snap.set_archived("", true).unwrap_err();
    assert_eq!(err.kind(), io::ErrorKind::InvalidInput);
    assert!(home.tree().is_empty());
}

#[test]
fn a_failing_write_is_an_error() {
    let home = Home::empty();
    let mut paths = home.paths();
    let blocker = home.path().join("blocker");
    fs::write(&blocker, "file").unwrap();
    paths.labels_file = blocker.join("sessions.json");
    let snap = Snapshotter::new(paths, None);
    assert!(snap.rename(ID_MESSY, "Mine").is_err());
    assert!(snap.set_archived(ID_MESSY, true).is_err());
    assert_eq!(fs::read_to_string(&blocker).unwrap(), "file");
}
