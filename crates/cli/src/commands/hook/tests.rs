//! Tests for `pult hook`: an event ends up in the status record; a `SessionStart` of a
//! conversation that already runs elsewhere prints the warning line; anything that goes
//! wrong still exits 0 without a word.

use std::fs;
use std::io::{self, Read};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use pult_core::hooks::second_copy::{SecondCopy, message};
use pult_core::hooks::state::{HookStatus, store};
use pult_core::sessions::Paths;
use pult_core::testing::{FakeProcesses, fixture, registry_entry, started_at};
use serde_json::{Value, json};

use super::{MAX_INPUT_BYTES, run};
use crate::context::Context;
use crate::test_support::{Broken, Home, NOW_MS, PANE, PARENT_PID, ctx, run_with, tree};

const SESSION: &str = "00000000-0000-4000-8000-00000000c0de";

/// Where `pult hook` keeps the status records of `home`.
fn state_dir(home: &Path) -> PathBuf {
    Paths::from_home(home).state_dir
}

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

/// Another `claude` running [`SESSION`], and when the registry says it started.
const COPY: u32 = 4300;
const STARTED: &str = "Thu Nov  2 07:05:09 2023";

/// A home whose registry holds an entry for [`SESSION`] per `(pid, tmux location)`.
fn registry_home(entries: &[(u32, Option<&str>)]) -> Home {
    let home = Home::empty();
    let dir = Paths::from_home(home.path()).registry_dir;
    fs::create_dir_all(&dir).unwrap();
    for &(pid, tmux) in entries {
        let mut entry = registry_entry(pid, SESSION);
        entry["procStart"] = json!(STARTED);
        if let Some(location) = tmux {
            entry["tmux"] = json!(location);
        }
        fs::write(dir.join(format!("{pid}.json")), entry.to_string()).unwrap();
    }
    home
}

/// [`ctx`] around `home` where the hook's parent and [`COPY`] are alive.
fn live_ctx(home: &Home) -> Context<FakeProcesses> {
    let procs = FakeProcesses::new([PARENT_PID, COPY].map(|pid| (pid, started_at(STARTED))));
    Context {
        procs,
        ..ctx(Some(home.path()))
    }
}

/// Runs `pult hook` in `ctx` with `input`, checks the exit code 0 and an empty stderr, and
/// returns stdout.
fn hook_out(ctx: &Context<FakeProcesses>, input: &[u8]) -> String {
    let (code, out, err) = run_with(ctx, &["hook"], &mut &input[..]);
    assert_eq!((code, err), (ExitCode::SUCCESS, String::new()));
    out
}

fn record_written(home: &Home) -> bool {
    store::read(&state_dir(home.path()), SESSION).is_some()
}

#[test]
fn a_session_start_of_a_live_copy_prints_the_warning_as_json() {
    let home = registry_home(&[(PARENT_PID, None), (COPY, Some("pult-3:@1.%2"))]);
    let out = hook_out(&live_ctx(&home), &event("session_start_startup"));
    let expected = message(&SecondCopy {
        pid: COPY,
        tmux_session: Some("pult-3".to_string()),
    });
    assert_eq!(out.lines().count(), 1, "{out}");
    assert!(out.ends_with('\n'), "{out}");
    let line: Value = serde_json::from_str(&out).unwrap();
    assert_eq!(line, json!({ "systemMessage": expected }));
    assert_eq!(
        store::read(&state_dir(home.path()), SESSION).map(|s| s.status),
        Some(HookStatus::Idle)
    );
}

#[test]
fn the_hooks_own_claude_is_no_second_copy() {
    let home = registry_home(&[(PARENT_PID, Some("pult-1:@1.%1"))]);
    assert_eq!(
        hook_out(&live_ctx(&home), &event("session_start_startup")),
        ""
    );
    assert!(record_written(&home));
}

#[test]
fn other_events_print_nothing_even_with_a_live_copy() {
    let home = registry_home(&[(PARENT_PID, None), (COPY, None)]);
    assert_eq!(hook_out(&live_ctx(&home), &event("user_prompt_submit")), "");
    assert!(record_written(&home));
}

#[test]
fn an_unknown_parent_prints_nothing() {
    let home = registry_home(&[(PARENT_PID, None), (COPY, None)]);
    let ctx = Context {
        parent_pid: None,
        ..live_ctx(&home)
    };
    assert_eq!(hook_out(&ctx, &event("session_start_startup")), "");
    let state = store::read(&state_dir(home.path()), SESSION).expect("a record");
    assert_eq!(state.pid, None);
}

#[test]
fn an_oversized_session_start_prints_nothing_even_with_a_live_copy() {
    let home = registry_home(&[(PARENT_PID, None), (COPY, None)]);
    let mut input = event("session_start_startup");
    input.resize(MAX_INPUT_BYTES + 1, b' ');
    assert_eq!(hook_out(&live_ctx(&home), &input), "");
    assert!(!record_written(&home));
}

#[test]
fn a_closed_stdout_loses_only_the_warning() {
    let home = registry_home(&[(PARENT_PID, None), (COPY, None)]);
    let input = event("session_start_startup");
    let code = run(&live_ctx(&home), &mut &input[..], &mut Broken);
    assert_eq!(code, ExitCode::SUCCESS);
    assert!(record_written(&home));
}
