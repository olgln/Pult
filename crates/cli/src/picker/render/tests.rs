//! Frames as plain lines (the ANSI stripped), plus the ANSI codes asserted where they matter:
//! the clear, the selection, the group line, the status colours, the line ends.

use pult_core::sessions::{Place, Status};

use super::*;
use crate::picker::keys::Key;

/// 2026-11-19 12:00:00 UTC.
const NOW: u64 = 1_795_089_600_000;
const MINUTE: u64 = 60_000;

fn session(title: &str, status: Status, here: bool, minutes_ago: u64) -> Item {
    Item::Session {
        id: title.to_string(),
        status,
        place: Some(Place::Pult),
        project: "acme-api".to_string(),
        title: title.to_string(),
        since: NOW - minutes_ago * MINUTE,
        here,
    }
}

fn sample() -> Vec<Item> {
    vec![
        Item::NewHere,
        session("Fix the build", Status::NeedsYou, true, 5),
        session("Write docs", Status::Idle, false, 120),
    ]
}

/// The frame without its leading clear, split into lines.
fn raw_lines(frame: &str) -> Vec<String> {
    let body = frame
        .strip_prefix(CLEAR)
        .expect("a frame starts with clear and home");
    body.split("\r\n").map(String::from).collect()
}

/// The text of `line` without SGR sequences.
fn plain(line: &str) -> String {
    let mut out = String::new();
    let mut chars = line.chars();
    while let Some(c) = chars.next() {
        if c == '\x1b' {
            chars.by_ref().find(|c| c.is_ascii_alphabetic());
        } else {
            out.push(c);
        }
    }
    out
}

fn plain_lines(frame: &str) -> Vec<String> {
    raw_lines(frame).iter().map(|line| plain(line)).collect()
}

#[test]
fn a_frame_has_header_rows_blank_lines_and_footer() {
    let state = State::new(sample(), list_rows(7));
    let text = frame(&state, NOW, 80, 7);
    assert!(!text.ends_with('\n'));
    assert_eq!(text.matches('\n').count(), text.matches("\r\n").count());
    let lines = plain_lines(&text);
    assert_eq!(
        lines,
        [
            HEADER.to_string(),
            format!("{:<80}", "› + New session here"),
            format!(
                "{:<80}",
                "  needs_you   pult       acme-api  Fix the build  5m"
            ),
            format!(
                "{:<80}",
                "  idle        pult       acme-api  Write docs  2h"
            ),
            String::new(),
            String::new(),
            FOOTER.to_string(),
        ]
    );
}

#[test]
fn the_ansi_marks_selection_groups_and_statuses() {
    let mut state = State::new(sample(), 5);
    let lines = raw_lines(&frame(&state, NOW, 60, 7));
    assert!(lines[0].starts_with("\x1b[1mpult"));
    // The selection is reversed; the end of each group is underlined.
    assert!(lines[1].starts_with("\x1b[7m\x1b[4m"));
    assert!(lines[1].ends_with("\x1b[24m\x1b[27m"));
    assert!(lines[2].starts_with("\x1b[4m  \x1b[33mneeds_you  \x1b[39m"));
    assert!(lines[3].starts_with("  idle "), "{:?}", lines[3]);
    assert!(lines[6].starts_with("\x1b[2m↑↓"));
    state.apply(Key::Down);
    let lines = raw_lines(&frame(&state, NOW, 60, 7));
    assert!(lines[1].starts_with("\x1b[4m  \x1b[1m+ New"));
    assert!(lines[2].starts_with("\x1b[7m\x1b[4m› "));
}

#[test]
fn every_status_has_its_colour() {
    let items: Vec<Item> = Status::ALL
        .into_iter()
        .map(|status| session("t", status, false, 0))
        .collect();
    let state = State::new(items, 6);
    let lines = raw_lines(&frame(&state, NOW, 80, 8));
    let starts = [
        "\x1b[36m", "\x1b[33m", "\x1b[32m", "", "\x1b[31m", "\x1b[2m",
    ];
    for (line, on) in lines[1..7].iter().zip(starts) {
        let rest = line.trim_start_matches("\x1b[7m").trim_start_matches("› ");
        assert!(rest.trim_start().starts_with(on), "{line:?}");
    }
    assert!(plain(&lines[1]).trim_end().ends_with("t  now"));
}

#[test]
fn the_filter_shows_in_the_header_and_no_match_is_said() {
    let mut state = State::new(sample(), 5);
    for c in "zz".chars() {
        state.apply(Key::Char(c));
    }
    let lines = plain_lines(&frame(&state, NOW, 80, 5));
    assert_eq!(lines[0], format!("{HEADER}  filter: zz"));
    assert_eq!(lines[1], format!("  {NO_MATCH}"));
    assert_eq!(lines.len(), 5);
}

#[test]
fn rows_are_cut_to_the_width_by_characters_keeping_the_age() {
    let title = "Очень длинный заголовок сессии про миграцию базы данных";
    let items = vec![
        session(title, Status::Done, true, 3 * 1440),
        session(
            "中文标题很长很长很长很长很长很长很长",
            Status::Working,
            true,
            0,
        ),
    ];
    let state = State::new(items, 5);
    let lines = plain_lines(&frame(&state, NOW, 50, 5));
    for line in &lines[1..3] {
        assert_eq!(line.chars().count(), 50, "{line}");
    }
    assert!(lines[1].starts_with("› done        pult       acme-api  Очень"));
    assert!(lines[1].ends_with("…  3d"), "{}", lines[1]);
    assert!(lines[2].ends_with("…  now"), "{}", lines[2]);
    let lines = plain_lines(&frame(&state, NOW, 10, 5));
    assert_eq!(lines[0], "pult — pi…");
    assert_eq!(lines[1], "› done   …");
    assert_eq!(lines[4], "↑↓ move ·…");
}

#[test]
fn a_tiny_width_keeps_only_what_fits() {
    let state = State::new(sample(), 3);
    let lines = plain_lines(&frame(&state, NOW, 36, 5));
    // No room for the title: only the age is cut in.
    assert_eq!(lines[2], "  needs_you   pult       acme-api  …");
    let lines = plain_lines(&frame(&state, NOW, 0, 5));
    assert!(lines.iter().all(String::is_empty));
}

#[test]
fn a_list_taller_than_the_screen_shows_the_viewport() {
    let items: Vec<Item> = std::iter::once(Item::NewHere)
        .chain((1..=9).map(|n| session(&format!("s{n}"), Status::Idle, false, 1)))
        .collect();
    let mut state = State::new(items, list_rows(5));
    state.apply(Key::End);
    let lines = plain_lines(&frame(&state, NOW, 45, 5));
    assert_eq!(lines.len(), 5);
    let titles: Vec<String> = lines[1..4]
        .iter()
        .map(|l| l.chars().skip(35).take(2).collect())
        .collect();
    assert_eq!(titles, ["s7", "s8", "s9"]);
    assert!(lines[3].starts_with('›'));
    assert_eq!(list_rows(1), 1);
}
