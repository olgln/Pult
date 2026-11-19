//! State transitions: moving, filtering, cancelling, picking, and the viewport following the
//! selection at both ends of a list taller than it.

use pult_core::sessions::Status;

use super::*;

/// A session item titled `title` in project `project`.
fn session(title: &str, project: &str) -> Item {
    Item::Session {
        id: title.to_string(),
        status: Status::Idle,
        place: None,
        project: project.to_string(),
        title: title.to_string(),
        since: 0,
        here: false,
    }
}

/// "New session here" and `count` sessions titled `s1`, `s2`, ...
fn list(count: usize) -> Vec<Item> {
    let sessions = (1..=count).map(|n| session(&format!("s{n}"), "proj"));
    std::iter::once(Item::NewHere).chain(sessions).collect()
}

fn keys(state: &mut State, keys: &[Key]) -> Vec<Step> {
    keys.iter().map(|&key| state.apply(key)).collect()
}

#[test]
fn starts_on_new_here_with_everything_shown() {
    let state = State::new(list(2), 10);
    assert_eq!(state.items().len(), 3);
    assert_eq!(state.matches(), [0, 1, 2]);
    assert_eq!(state.selected(), Some(0));
    assert_eq!(state.visible(), 0..3);
    assert_eq!(state.filter(), "");
}

#[test]
fn moving_stays_inside_the_list_and_enter_picks() {
    let mut state = State::new(list(2), 10);
    assert_eq!(keys(&mut state, &[Key::Up]), [Step::Continue]);
    assert_eq!(state.selected(), Some(0));
    keys(&mut state, &[Key::Down, Key::Down, Key::Down]);
    assert_eq!(state.selected(), Some(2));
    assert_eq!(state.apply(Key::Enter), Step::Pick(2));
    keys(&mut state, &[Key::Home]);
    assert_eq!(state.apply(Key::Enter), Step::Pick(0));
    keys(&mut state, &[Key::End]);
    assert_eq!(state.selected(), Some(2));
    keys(&mut state, &[Key::PageUp]);
    assert_eq!(state.selected(), Some(0));
    keys(&mut state, &[Key::PageDown]);
    assert_eq!(state.selected(), Some(2));
}

#[test]
fn the_viewport_follows_the_selection_at_both_ends() {
    // 1 + 9 items, 3 rows.
    let mut state = State::new(list(9), 3);
    keys(&mut state, &[Key::Down, Key::Down]);
    assert_eq!(state.visible(), 0..3);
    keys(&mut state, &[Key::Down]);
    assert_eq!((state.selected(), state.visible()), (Some(3), 1..4));
    keys(&mut state, &[Key::End]);
    assert_eq!((state.selected(), state.visible()), (Some(9), 7..10));
    keys(&mut state, &[Key::Up, Key::Up]);
    assert_eq!((state.selected(), state.visible()), (Some(7), 7..10));
    keys(&mut state, &[Key::Up]);
    assert_eq!((state.selected(), state.visible()), (Some(6), 6..9));
    keys(&mut state, &[Key::PageUp]);
    assert_eq!((state.selected(), state.visible()), (Some(3), 3..6));
    keys(&mut state, &[Key::PageDown, Key::PageDown]);
    assert_eq!((state.selected(), state.visible()), (Some(9), 7..10));
    keys(&mut state, &[Key::Home]);
    assert_eq!((state.selected(), state.visible()), (Some(0), 0..3));
}

#[test]
fn a_zero_height_viewport_still_shows_the_selection() {
    let mut state = State::new(list(3), 0);
    assert_eq!(state.visible(), 0..1);
    keys(&mut state, &[Key::Down, Key::Down]);
    assert_eq!(state.visible(), 2..3);
}

#[test]
fn typing_filters_titles_and_projects_ignoring_case() {
    let items = vec![
        Item::NewHere,
        session("Fix the Build", "acme-api"),
        session("Привет мир", "web"),
        session("notes", "ACME-web"),
    ];
    let mut state = State::new(items, 10);
    keys(&mut state, &[Key::End, Key::Char('A'), Key::Char('c')]);
    assert_eq!(state.filter(), "Ac");
    assert_eq!(state.matches(), [1, 3]);
    assert_eq!(state.selected(), Some(0));
    assert_eq!(state.apply(Key::Enter), Step::Pick(1));
    keys(&mut state, &[Key::Backspace, Key::Backspace]);
    assert_eq!(state.matches(), [0, 1, 2, 3]);
    keys(&mut state, &[Key::Char('П'), Key::Char('Р')]);
    assert_eq!(state.matches(), [2]);
    // Backspace on an empty filter changes nothing.
    keys(&mut state, &[Key::Escape, Key::Down, Key::Backspace]);
    assert_eq!((state.filter(), state.selected()), ("", Some(1)));
}

#[test]
fn a_filter_with_no_match_picks_nothing() {
    let mut state = State::new(list(2), 10);
    keys(&mut state, &[Key::Char('z')]);
    assert!(state.matches().is_empty());
    assert_eq!(state.selected(), None);
    assert_eq!(state.visible(), 0..0);
    let steps = keys(&mut state, &[Key::Down, Key::Up, Key::End, Key::Enter]);
    assert_eq!(steps, [Step::Continue; 4]);
    // Escape clears the filter first, then cancels.
    assert_eq!(state.apply(Key::Escape), Step::Continue);
    assert_eq!(state.matches(), [0, 1, 2]);
    assert_eq!(state.apply(Key::Escape), Step::Cancel);
}

#[test]
fn new_here_matches_only_the_empty_filter() {
    let mut state = State::new(vec![Item::NewHere, session("new session", "here")], 10);
    keys(&mut state, &[Key::Char('n')]);
    assert_eq!(state.matches(), [1]);
}

#[test]
fn ctrl_c_cancels_even_with_a_filter() {
    let mut state = State::new(list(1), 10);
    keys(&mut state, &[Key::Char('s')]);
    assert_eq!(state.apply(Key::CtrlC), Step::Cancel);
}

#[test]
fn an_empty_list_cancels_or_waits() {
    let mut state = State::new(Vec::new(), 5);
    assert_eq!(state.selected(), None);
    let steps = keys(
        &mut state,
        &[Key::Down, Key::PageDown, Key::End, Key::Enter],
    );
    assert_eq!(steps, [Step::Continue; 4]);
    assert_eq!(state.apply(Key::Escape), Step::Cancel);
}
