use serde_json::{Value, json};

use super::*;
use crate::processes::ProcessStart;
use crate::testing::{FakeHome, FakeProcesses, registry_entry, started_at};

const ID: &str = "00000000-0000-4000-8000-000000000001";
const OTHER_ID: &str = "00000000-0000-4000-8000-000000000002";
const STARTED: &str = "Tue Nov 14 22:13:20 2023";
/// The `claude` that fired the hook.
const OWN: u32 = 500;
/// A shell between that `claude` and the hook.
const SHELL: u32 = 600;
/// Another `claude` with the same conversation.
const COPY: u32 = 700;

/// A registry entry for `pid` running `id`, started at [`STARTED`], in `tmux` when given.
fn entry(pid: u32, id: &str, tmux: Option<&str>) -> Value {
    let mut e = registry_entry(pid, id);
    e["procStart"] = json!(STARTED);
    if let Some(location) = tmux {
        e["tmux"] = json!(location);
    }
    e
}

/// A home whose registry holds `entries`.
fn home(entries: &[Value]) -> FakeHome {
    let home = FakeHome::new("second-copy");
    for e in entries {
        home.add_registry_entry(e);
    }
    home
}

/// A table where `alive` pids run since [`STARTED`] and the shell's parent is [`OWN`].
fn table(alive: &[u32]) -> FakeProcesses {
    FakeProcesses::new(alive.iter().map(|&pid| (pid, started_at(STARTED)))).with_parent(SHELL, OWN)
}

fn event(name: &str, id: &str) -> String {
    json!({ "hook_event_name": name, "session_id": id, "source": "resume" }).to_string()
}

/// [`check`] for a `SessionStart` of [`ID`] fired through the shell.
fn start(home: &FakeHome, procs: &FakeProcesses) -> Option<String> {
    let json = event("SessionStart", ID);
    check(&home.paths().registry_dir, &json, Some(SHELL), procs)
}

#[test]
fn no_other_entry_gives_no_warning() {
    let procs = table(&[OWN]);
    assert_eq!(start(&home(&[]), &procs), None);
    let unrelated = home(&[entry(OWN, ID, None), entry(COPY, OTHER_ID, None)]);
    assert_eq!(start(&unrelated, &table(&[OWN, COPY])), None);
}

#[test]
fn the_own_entry_never_warns() {
    let h = home(&[entry(OWN, ID, Some("pult-1:@1.%1"))]);
    let procs = table(&[OWN]);
    // Through the shell, and with the hook a direct child of `claude`.
    assert_eq!(start(&h, &procs), None);
    let json = event("SessionStart", ID);
    assert_eq!(
        check(&h.paths().registry_dir, &json, Some(OWN), &procs),
        None
    );
}

#[test]
fn another_live_copy_in_an_owned_session() {
    let h = home(&[entry(OWN, ID, None), entry(COPY, ID, Some("pult-3:@1.%2"))]);
    assert_eq!(
        start(&h, &table(&[OWN, COPY])).as_deref(),
        Some(
            "This session is already open in tmux session pult-3 (pid 700). \
             Exit this copy and run: pult attach 3"
        )
    );
}

#[test]
fn another_live_copy_in_another_tmux_session() {
    let h = home(&[entry(OWN, ID, None), entry(COPY, ID, Some("work:@3.%7"))]);
    assert_eq!(
        start(&h, &table(&[OWN, COPY])).as_deref(),
        Some(
            "This session is already open in tmux session work (pid 700). \
             Exit this copy and run: tmux attach -t work"
        )
    );
}

#[test]
fn another_live_copy_outside_tmux() {
    let h = home(&[entry(OWN, ID, None), entry(COPY, ID, None)]);
    assert_eq!(
        start(&h, &table(&[OWN, COPY])).as_deref(),
        Some(
            "This session is already open in another terminal (pid 700). \
             Exit this copy and continue there."
        )
    );
}

#[test]
fn a_dead_or_unknown_copy_never_warns() {
    let h = home(&[entry(OWN, ID, None), entry(COPY, ID, Some("work:@3.%7"))]);
    // Gone, reused by a later process, or the table cannot tell.
    assert_eq!(start(&h, &table(&[OWN])), None);
    let reused = FakeProcesses::new([
        (OWN, started_at(STARTED)),
        (COPY, started_at("Wed Nov 15 22:13:20 2023")),
    ])
    .with_parent(SHELL, OWN);
    assert_eq!(start(&h, &reused), None);
    let unknown = FakeProcesses::new([(COPY, ProcessStart::Unknown)]).with_parent(SHELL, OWN);
    assert_eq!(start(&h, &unknown), None);
    // No `procStart` to compare with: unknown, too.
    let no_start = home(&[registry_entry(COPY, ID)]);
    assert_eq!(start(&no_start, &table(&[COPY])), None);
}

#[test]
fn only_session_start_is_checked() {
    let h = home(&[entry(COPY, ID, None)]);
    let procs = table(&[COPY]);
    let dir = h.paths().registry_dir;
    for name in ["PreToolUse", "Stop", "SessionEnd", "sessionstart"] {
        assert_eq!(check(&dir, &event(name, ID), Some(SHELL), &procs), None);
    }
    assert!(check(&dir, &event("SessionStart", ID), Some(SHELL), &procs).is_some());
}

#[test]
fn unusable_input_or_parent_never_warns() {
    let h = home(&[entry(COPY, ID, None)]);
    let procs = table(&[COPY]);
    let dir = h.paths().registry_dir;
    let no_id = json!({ "hook_event_name": "SessionStart" }).to_string();
    for bad in [
        "",
        "not json",
        "[1, 2]",
        "{\"session_id\": 7}",
        no_id.as_str(),
    ] {
        assert_eq!(check(&dir, bad, Some(SHELL), &procs), None, "{bad:?}");
    }
    assert_eq!(check(&dir, &event("SessionStart", ID), None, &procs), None);
}

#[test]
fn a_copy_in_tmux_is_preferred() {
    let h = home(&[
        entry(COPY, ID, None),
        entry(COPY + 1, ID, Some("pult-2:@1.%1")),
    ]);
    let entries = read_dir(&h.paths().registry_dir);
    let both = table(&[COPY, COPY + 1]);
    let found = find(&entries, ID, &[OWN], &both).unwrap();
    assert_eq!(found.pid, COPY + 1);
    assert_eq!(found.tmux_session.as_deref(), Some("pult-2"));
    // The one in tmux is dead: the other is found.
    let found = find(&entries, ID, &[OWN], &table(&[COPY])).unwrap();
    assert_eq!(
        found,
        SecondCopy {
            pid: COPY,
            tmux_session: None
        }
    );
    assert_eq!(find(&entries, ID, &[COPY, COPY + 1], &both), None);
}

#[test]
fn only_pult_and_a_number_is_an_owned_name() {
    let tmux = |name: &str| {
        message(&SecondCopy {
            pid: 1,
            tmux_session: Some(name.to_string()),
        })
    };
    assert!(tmux("pult-12").ends_with("run: pult attach 12"));
    for name in [
        "pult-",
        "pult-x",
        "pult-3a",
        "pult-99999999999999999999999",
        "my-pult-3",
    ] {
        assert!(
            tmux(name).ends_with(&format!("run: tmux attach -t {name}")),
            "{name}"
        );
    }
}
