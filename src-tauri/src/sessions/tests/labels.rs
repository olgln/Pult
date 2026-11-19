//! The user's own title and the archive through the feed: each change is sent to the
//! subscriber at once (the labels file is not watched); a refused id or an unwritable
//! labels file is an error and sends nothing.

use std::io::ErrorKind;

use pult_core::sessions::Paths;

use super::super::SessionFeed;
use crate::test_support::{TempHome, recording_subscriber};

const ID: &str = "00000000-0000-4000-8000-0000000000c1";

fn feed(home: &TempHome) -> SessionFeed {
    SessionFeed::new(Paths::from_home(home.path()), None)
}

#[test]
fn a_rename_is_sent_at_once_and_a_blank_title_restores_the_automatic_one() {
    let home = TempHome::with_fixtures();
    home.add_live_entry(ID);
    let feed = feed(&home);
    let (sub, lists) = recording_subscriber();
    feed.subscribe(sub);
    let automatic = lists.row(ID).expect("the live row").title;
    assert_ne!(automatic, "My own title");

    feed.rename(ID, "My own title").unwrap();
    assert_eq!(
        lists.len(),
        2,
        "the labels file is not watched: sent at once"
    );
    assert_eq!(lists.row(ID).unwrap().title, "My own title");

    feed.rename(ID, "My own title").unwrap();
    assert_eq!(lists.len(), 2, "unchanged: nothing sent");

    feed.rename(ID, "   ").unwrap();
    assert_eq!(lists.len(), 3);
    assert_eq!(lists.row(ID).unwrap().title, automatic);
}

#[test]
fn archiving_is_sent_at_once_and_restoring_clears_it() {
    let home = TempHome::with_fixtures();
    home.add_live_entry(ID);
    let feed = feed(&home);
    feed.set_archived(ID, true).unwrap();
    assert!(
        !feed.refresh(),
        "changed before any subscriber: nothing sent"
    );

    let (sub, lists) = recording_subscriber();
    feed.subscribe(sub);
    assert!(lists.row(ID).unwrap().archived);

    feed.set_archived(ID, false).unwrap();
    assert_eq!(lists.len(), 2);
    assert!(!lists.row(ID).unwrap().archived);

    feed.set_archived(ID, true).unwrap();
    assert_eq!(lists.len(), 3);
    assert!(lists.row(ID).unwrap().archived);
}

#[test]
fn a_refused_id_or_an_unwritable_labels_file_is_an_error() {
    let home = TempHome::with_fixtures();
    home.add_live_entry(ID);
    let feed = feed(&home);
    let (sub, lists) = recording_subscriber();
    feed.subscribe(sub);

    let refused = feed.rename("../x", "Title").unwrap_err();
    assert_eq!(refused.kind(), ErrorKind::InvalidInput);
    let refused = feed.set_archived("", true).unwrap_err();
    assert_eq!(refused.kind(), ErrorKind::InvalidInput);

    // A folder where the labels file belongs: the file cannot be written over it.
    std::fs::create_dir_all(home.paths().labels_file).unwrap();
    assert!(feed.rename(ID, "Title").is_err());
    assert!(feed.set_archived(ID, true).is_err());
    assert_eq!(lists.len(), 1, "nothing changed: nothing sent");
}
