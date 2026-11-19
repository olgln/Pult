//! The picker splits rows by folder and orders each part: running rows by urgency and
//! title, then stopped rows newest first; ties never depend on chance.

use std::path::Path;

use super::*;
use crate::testing::session_row;

const HERE: &str = "/home/dev/acme-api";

/// A row in `cwd` that may be running, with `status` and `title`.
fn running(id: &str, cwd: &str, status: Status, title: &str) -> Session {
    Session {
        cwd: Some(cwd.to_string()),
        status,
        title: title.to_string(),
        liveness: SessionLiveness::Alive,
        ..session_row(id)
    }
}

/// A row in `cwd` that nothing runs, last active at `since`.
fn stopped(id: &str, cwd: &str, since: u64) -> Session {
    Session {
        cwd: Some(cwd.to_string()),
        since,
        ..session_row(id)
    }
}

fn ids(rows: &[&Session]) -> Vec<String> {
    rows.iter().map(|row| row.id.clone()).collect()
}

#[test]
fn splits_by_folder_ignoring_a_trailing_slash() {
    let rows = vec![
        stopped("a", HERE, 1),
        stopped("b", "/home/dev/acme-api/", 2),
        stopped("c", "/home/dev/acme-web", 3),
        stopped("d", "/home/dev", 4),
        session_row("e"),
    ];
    let order = pick_order(&rows, Path::new(HERE));
    assert_eq!(ids(&order.here), ["b", "a"]);
    assert_eq!(ids(&order.others), ["d", "c", "e"]);

    let order = pick_order(&rows, Path::new("/home/dev/acme-api/"));
    assert_eq!(ids(&order.here), ["b", "a"]);
}

#[test]
fn empty_input_gives_empty_lists() {
    let order = pick_order(&[], Path::new(HERE));
    assert!(order.here.is_empty() && order.others.is_empty());
}

#[test]
fn running_rows_come_first_by_urgency() {
    let rows = vec![
        stopped("s", HERE, 9_999),
        running("idle", HERE, Status::Idle, "t"),
        running("working", HERE, Status::Working, "t"),
        running("done", HERE, Status::Done, "t"),
        running("odd", HERE, Status::NotRunning, "t"),
        running("error", HERE, Status::Error, "t"),
        running("needs", HERE, Status::NeedsYou, "t"),
    ];
    let order = pick_order(&rows, Path::new(HERE));
    assert_eq!(
        ids(&order.here),
        ["needs", "error", "done", "working", "idle", "odd", "s"]
    );
}

#[test]
fn unknown_liveness_counts_as_running() {
    let unknown = Session {
        liveness: SessionLiveness::Unknown,
        ..running("u", HERE, Status::Idle, "t")
    };
    let rows = vec![stopped("s", HERE, 5), unknown];
    assert_eq!(ids(&pick_order(&rows, Path::new(HERE)).here), ["u", "s"]);
}

#[test]
fn same_status_sorts_by_title_ignoring_case_then_id() {
    let rows = vec![
        running("3", "/elsewhere", Status::Idle, "beta"),
        running("2", "/elsewhere", Status::Idle, "Alpha"),
        running("1", "/elsewhere", Status::Idle, "alpha"),
        running("0", "/elsewhere", Status::Idle, "Beta"),
    ];
    let order = pick_order(&rows, Path::new(HERE));
    assert_eq!(ids(&order.others), ["1", "2", "0", "3"]);
}

#[test]
fn stopped_rows_sort_newest_first_then_id() {
    let rows = vec![
        stopped("b", HERE, 10),
        stopped("c", HERE, 30),
        stopped("a", HERE, 10),
        stopped("d", HERE, 20),
    ];
    assert_eq!(
        ids(&pick_order(&rows, Path::new(HERE)).here),
        ["c", "d", "a", "b"]
    );
}

#[test]
fn duplicate_ids_fall_back_to_the_exact_title_then_input_order() {
    let rows = vec![
        running("x", HERE, Status::Idle, "abc"),
        running("x", HERE, Status::Idle, "ABC"),
        stopped("y", HERE, 1),
        Session {
            title: "second".to_string(),
            ..stopped("y", HERE, 1)
        },
    ];
    let order = pick_order(&rows, Path::new(HERE));
    let titles: Vec<&str> = order.here.iter().map(|row| row.title.as_str()).collect();
    assert_eq!(titles, ["ABC", "abc", "second", "y"]);
}

#[test]
fn the_order_does_not_depend_on_the_input_order() {
    let mut rows = vec![
        running("n", HERE, Status::NeedsYou, "fix"),
        running("w", HERE, Status::Working, "build"),
        stopped("s1", HERE, 3),
        stopped("s2", HERE, 7),
        running("o", "/elsewhere", Status::Done, "docs"),
        stopped("o2", "/elsewhere", 1),
    ];
    let first = pick_order(&rows, Path::new(HERE));
    let (here, others) = (ids(&first.here), ids(&first.others));
    rows.reverse();
    let second = pick_order(&rows, Path::new(HERE));
    assert_eq!(ids(&second.here), here);
    assert_eq!(ids(&second.others), others);
    assert_eq!(here, ["n", "w", "s2", "s1"]);
    assert_eq!(others, ["o", "o2"]);
}

#[test]
fn archived_rows_are_left_out() {
    let archived = |row: Session| Session {
        archived: true,
        ..row
    };
    let rows = vec![
        archived(running("a", HERE, Status::NeedsYou, "A")),
        stopped("b", HERE, 2),
        archived(stopped("c", "/home/dev/acme-web", 3)),
        archived(session_row("d")),
        session_row("e"),
    ];
    let order = pick_order(&rows, Path::new(HERE));
    assert_eq!(ids(&order.here), ["b"]);
    assert_eq!(ids(&order.others), ["e"]);
}
