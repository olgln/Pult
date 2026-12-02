//! The picker's rows come in `pick_order`'s order, after "New session here", with the
//! fields a row shows.

use std::path::Path;

use pult_core::sessions::{Place, SessionLiveness, Status};
use pult_core::testing::session_row;

use super::*;

const HERE: &str = "/work/acme-api";

#[test]
fn new_here_first_then_this_folder_then_the_rest() {
    let rows = vec![
        session_row("other"),
        Session {
            cwd: Some(HERE.to_string()),
            since: 5,
            ..session_row("here-old")
        },
        Session {
            cwd: Some(format!("{HERE}/")),
            status: Status::NeedsYou,
            place: Some(Place::Pult),
            liveness: SessionLiveness::Alive,
            title: "Fix the build".to_string(),
            since: 7,
            ..session_row("here-live")
        },
    ];
    let list = items(&rows, Path::new(HERE));
    let groups: Vec<u8> = list.iter().map(Item::group).collect();
    assert_eq!(groups, [0, 1, 1, 2]);
    assert_eq!(list[0], Item::NewHere);
    assert_eq!(
        list[1],
        Item::Session {
            id: "here-live".to_string(),
            status: Status::NeedsYou,
            place: Some(Place::Pult),
            project: "project".to_string(),
            title: "Fix the build".to_string(),
            since: 7,
            here: true,
        }
    );
    assert!(matches!(&list[2], Item::Session { id, .. } if id == "here-old"));
    assert!(matches!(&list[3], Item::Session { id, here: false, .. } if id == "other"));
}

#[test]
fn an_empty_list_still_offers_a_new_session() {
    assert_eq!(items(&[], Path::new(HERE)), [Item::NewHere]);
}
