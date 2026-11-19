//! Tests for `pult hook`: an event ends up in the status record; anything that goes wrong
//! still exits 0 without a word.

use std::fs;
use std::io::{self, Read};
use std::path::Path;
use std::process::ExitCode;

use pult_core::hooks::state::{HookStatus, store};
use pult_core::testing::fixture;

use super::{MAX_INPUT_BYTES, state_dir};
use crate::test_support::{Broken, Home, NOW_MS, PANE, PARENT_PID, ctx, run_with, tree};

const SESSION: &str = "00000000-0000-4000-8000-00000000c0de";

fn event(name: &str) -> Vec<u8> {
    fs::read(fixture(&format!("hooks/{name}.json"))).unwrap()
}

/// Runs `pult hook` (plus `extra` arguments) in `home` with `input` as stdin and checks
/// that it was silent and exited 0.
fn hook_in(home: Option<&Path>, extra: &[&str], input: &mut dyn Read) {
    let mut list = vec!["hook"];
    list.extend_from_slice(extra);
    let result = run_with(&ctx(home), &list, input);
    assert_eq!(result, (ExitCode::SUCCESS, String::new(), String::new()));
}

#[test]
fn an_event_is_recorded_with_the_handlers_surroundings() {
    let home = Home::empty();
    hook_in(
        Some(home.path()),
        &[],
        &mut &event("user_prompt_submit")[..],
    );
    let state = store::read(&state_dir(home.path()), SESSION).expect("a record");
    assert_eq!(state.event, "UserPromptSubmit");
    assert_eq!(state.status, HookStatus::Working);
    assert_eq!(state.ts, NOW_MS);
    assert_eq!(state.pid, Some(PARENT_PID));
    assert_eq!(state.tmux_pane.as_deref(), Some(PANE));
    let files: Vec<_> = tree(home.path()).into_keys().collect();
    assert_eq!(
        files,
        [
            Path::new(".pult").to_path_buf(),
            Path::new(".pult/state").to_path_buf(),
            Path::new(".pult/state").join(format!("{SESSION}.json")),
        ]
    );
}

#[test]
fn arguments_after_hook_are_ignored() {
    let home = Home::empty();
    hook_in(
        Some(home.path()),
        &["--unknown", "extra"],
        &mut &event("session_start_startup")[..],
    );
    let state = store::read(&state_dir(home.path()), SESSION).expect("a record");
    assert_eq!(state.status, HookStatus::Idle);
}

#[test]
fn an_input_up_to_the_limit_is_read() {
    let home = Home::empty();
    let mut input = event("user_prompt_submit");
    input.resize(MAX_INPUT_BYTES, b' ');
    hook_in(Some(home.path()), &[], &mut &input[..]);
    assert!(store::read(&state_dir(home.path()), SESSION).is_some());
}

#[test]
fn bad_input_is_ignored_silently() {
    let mut oversized = event("user_prompt_submit");
    oversized.resize(MAX_INPUT_BYTES + 1, b' ');
    let mut not_utf8 = event("user_prompt_submit");
    not_utf8.push(0xff);
    let inputs: [&[u8]; 5] = [
        b"",
        b"not json at all",
        b"{\"hook_event_name\": \"Stop\"}",
        &oversized,
        &not_utf8,
    ];
    for input in inputs {
        let home = Home::empty();
        hook_in(Some(home.path()), &[], &mut &input[..]);
        assert!(tree(home.path()).is_empty(), "{} bytes", input.len());
    }
}

#[test]
fn an_unreadable_stdin_is_ignored_silently() {
    let home = Home::empty();
    hook_in(Some(home.path()), &[], &mut Broken);
    assert!(tree(home.path()).is_empty());
}

#[test]
fn a_missing_home_is_ignored_silently() {
    hook_in(None, &[], &mut &event("user_prompt_submit")[..]);
    hook_in(None, &[], &mut io::empty());
}

#[test]
fn an_unwritable_state_folder_is_ignored_silently() {
    let home = Home::empty();
    fs::create_dir_all(home.path().join(".pult")).unwrap();
    // A file where the folder should be: the record cannot be written.
    fs::write(state_dir(home.path()), "in the way").unwrap();
    hook_in(
        Some(home.path()),
        &[],
        &mut &event("user_prompt_submit")[..],
    );
    assert_eq!(fs::read(state_dir(home.path())).unwrap(), b"in the way");
}
