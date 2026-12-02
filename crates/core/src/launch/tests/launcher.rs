//! `Launcher::open` and `Launcher::new_session` end to end on a private tmux server: what is
//! started, attached to or left alone, and that nothing starts when anything is uncertain.

use std::cell::Cell;
use std::fs;
use std::path::{Path, PathBuf};

use super::super::opened::{attach, unknown};
use super::env::{Env, ID_A, ID_B, entry, is_unknown, running, started};
use crate::hooks::state::HookStatus;
use crate::launch::{CLAUDE_NOT_FOUND, ElsewhereReason, Launcher, OpenAction, Opened};
use crate::processes::{ProcessStart, ProcessTable};
use crate::sessions::Snapshotter;
use crate::testing::{FakeProcesses, hook_record, session_name as name};
use crate::tmux::Tmux;

#[test]
fn opening_a_session_that_does_not_run_starts_it_in_its_folder() {
    let mut env = Env::new();
    env.history(ID_A, &env.project());
    assert_eq!(env.open(ID_A, &running(&[])), started("pult-1"));

    assert_eq!(env.sessions(), ["pult-1"]);
    assert_eq!(env.option("pult-1", "@pult_owned"), "1");
    assert_eq!(env.option("pult-1", "@pult_resume"), ID_A);
    assert_eq!(env.option("pult-1", "status"), "off");
    let runs = env.runs(1);
    assert_eq!(runs[0].args, ["--resume", ID_A]);
    assert_eq!(runs[0].cwd, env.project().canonicalize().unwrap());
    let command = env.pane("pult-1", "#{pane_start_command}");
    assert!(command.contains("--resume"), "{command}");
    env.finish();
}

#[test]
fn a_session_alive_in_tmux_is_attached_without_starting() {
    let mut env = Env::new();
    env.history(ID_A, &env.project());
    env.server
        .query(&["new-session", "-d", "-s", "work", "/bin/sleep", "600"]);
    env.registry(&entry(4242, ID_A, "interactive", Some("work:@1.%1")));
    assert_eq!(
        env.open(ID_A, &running(&[4242])),
        attach(name("work"), false)
    );
    assert_eq!(env.sessions(), ["work"]);
    env.finish();
}

#[test]
fn a_session_alive_elsewhere_is_left_alone() {
    let mut env = Env::new();
    env.history(ID_A, &env.project());
    env.registry(&entry(4242, ID_A, "interactive", None));
    env.registry(&entry(4243, ID_B, "bg", None));
    // A job state makes it a background job rather than a spare worker.
    let state = serde_json::json!({"state": "working", "sessionId": ID_B});
    env.home.add_job("b0000002", &state);
    let procs = running(&[4242, 4243]);
    for (id, reason) in [
        (ID_A, ElsewhereReason::OtherTerminal),
        (ID_B, ElsewhereReason::BackgroundJob),
    ] {
        let message = reason.message().to_string();
        assert_eq!(env.open(id, &procs), Opened::Elsewhere { message });
    }
    assert!(env.sessions().is_empty());
    env.finish();
}

#[test]
fn an_uncertain_or_conflicting_session_starts_nothing() {
    let mut env = Env::new();
    env.history(ID_A, &env.project());
    env.history(ID_B, &env.project());
    // ID_A: the process runs, but its start time is not recorded.
    let mut no_start = entry(4242, ID_A, "interactive", None);
    no_start["procStart"] = serde_json::Value::Null;
    env.registry(&no_start);
    // ID_B: two live processes claim it.
    env.registry(&entry(4243, ID_B, "interactive", None));
    env.registry(&entry(4244, ID_B, "interactive", None));
    let procs = running(&[4242, 4243, 4244]);
    for id in [ID_A, ID_B] {
        let opened = env.open(id, &procs);
        assert!(is_unknown(&opened), "{id}: {opened:?}");
    }
    assert!(env.sessions().is_empty());
    env.finish();
}

#[test]
fn a_session_with_a_fresh_hook_record_but_no_registry_entry_starts_nothing() {
    let mut env = Env::new();
    env.history(ID_A, &env.project());
    // A `claude` that started a moment ago: its hook ran, the registry does not know it yet.
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_millis() as u64;
    env.home
        .add_hook_state(&hook_record(ID_A, HookStatus::Idle, now));
    let opened = env.open(ID_A, &running(&[]));
    assert!(is_unknown(&opened), "{opened:?}");
    assert!(env.sessions().is_empty());
    assert!(env.stand_in.runs().is_empty());
    env.finish();
}

#[test]
fn an_id_that_is_not_listed_is_unknown() {
    let mut env = Env::new();
    env.history(ID_A, &env.project());
    let opened = env.open(ID_B, &running(&[]));
    assert_eq!(opened, unknown("This session is not in the list any more."));
    assert!(env.sessions().is_empty());
    env.finish();
}

#[test]
fn a_missing_folder_starts_nothing() {
    let mut env = Env::new();
    let missing = env.home.path().join("gone");
    env.history(ID_A, &missing);
    let opened = env.open(ID_A, &running(&[]));
    let expected = format!("The project folder {} does not exist.", missing.display());
    assert_eq!(opened, unknown(expected));
    assert!(env.sessions().is_empty());
    env.finish();
}

/// Runs nothing for its first snapshot, but writes a registry entry for `id` (alive in a
/// plain terminal) on the first lookup, so the second snapshot sees it.
struct AppearsLater {
    registry_dir: PathBuf,
    id: &'static str,
    written: Cell<bool>,
    table: FakeProcesses,
}

impl ProcessTable for AppearsLater {
    fn start_time(&self, pid: u32) -> ProcessStart {
        if !self.written.replace(true) {
            let text = entry(5002, self.id, "interactive", None).to_string();
            fs::write(self.registry_dir.join("5002.json"), text).unwrap();
        }
        self.table.start_time(pid)
    }
}

#[test]
fn a_process_that_appears_between_the_snapshots_prevents_the_start() {
    let mut env = Env::new();
    env.history(ID_A, &env.project());
    // Another conversation's live entry makes the first snapshot look up a pid.
    env.registry(&entry(5001, ID_B, "interactive", None));
    let procs = AppearsLater {
        registry_dir: env.home.paths().registry_dir,
        id: ID_A,
        written: Cell::new(false),
        table: running(&[5001, 5002]),
    };
    let message = ElsewhereReason::OtherTerminal.message().to_string();
    assert_eq!(env.open(ID_A, &procs), Opened::Elsewhere { message });
    assert!(env.sessions().is_empty());
    env.finish();
}

#[test]
fn a_new_session_refuses_resume_flags() {
    let env = Env::new();
    for flag in ["--resume", "-c", "--session-id=x"] {
        let opened = env
            .launcher
            .new_session(&env.project(), &[flag.to_string()]);
        assert_eq!(
            opened,
            unknown(
                "These flags would resume an existing conversation; open it from the list instead."
            ),
            "{flag}"
        );
    }
    assert!(env.sessions().is_empty());
    env.finish();
}

#[test]
fn attach_needs_the_tmux_session_to_exist() {
    let env = Env::new();
    let action = OpenAction::Attach {
        tmux_session: name("pult-9"),
    };
    assert_eq!(
        env.launcher.settle(&action),
        unknown("Its tmux session pult-9 is gone.")
    );
    let broken = Launcher::new(Tmux::new("/nonexistent/tmux"));
    assert!(is_unknown(&broken.settle(&action)));
    env.finish();
}

#[test]
fn tmux_failures_start_nothing() {
    let env = Env::new();
    env.history(ID_A, &env.project());
    let tmux = Tmux::new("/nonexistent/tmux");
    let broken = Launcher::new(tmux.clone());
    // Listing fails before a new session.
    assert!(is_unknown(&broken.new_session(&env.project(), &[])));
    // The guard cannot list the tagged sessions.
    let mut snap = Snapshotter::new(env.home.paths(), Some(tmux));
    assert!(is_unknown(&broken.open(ID_A, &mut snap, &running(&[]))));
    // Creating fails for another reason than a taken name.
    let command = broken.command(vec!["claude".into(), "-p".into()]).unwrap();
    assert!(is_unknown(&broken.create(
        &[],
        &env.project(),
        &command,
        None
    )));
    env.finish();
}

#[test]
fn a_program_that_reads_as_an_option_is_refused() {
    let launcher = Launcher::new(Tmux::new("tmux"));
    assert!(launcher.clone().with_program("").is_none());
    assert!(launcher.with_program("-c").is_none());
}

#[test]
fn a_launcher_for_claude_starts_the_program_found_or_nothing() {
    use std::ffi::OsStr;
    use std::os::unix::ffi::OsStrExt;
    let tmux = Tmux::new("tmux");
    let found = Launcher::for_claude(tmux.clone(), Some(Path::new("/opt/x/claude")));
    assert_eq!(found.program(), Some("/opt/x/claude"));
    assert_eq!(Launcher::for_claude(tmux.clone(), None).program(), None);
    // A path that reads as an option is never started.
    let option = Launcher::for_claude(tmux.clone(), Some(Path::new("-claude")));
    assert_eq!(option.program(), None);
    // Neither is one that is not UTF-8.
    let odd = PathBuf::from(OsStr::from_bytes(b"/opt/\xff/claude"));
    assert_eq!(Launcher::for_claude(tmux, Some(&odd)).program(), None);
}

#[test]
fn without_a_program_nothing_starts_but_running_sessions_attach() {
    let mut env = Env::new();
    env.history(ID_A, &env.project());
    assert_eq!(
        env.launcher.program().map(Path::new),
        Some(env.stand_in.program())
    );
    env.launcher = env.launcher.clone().without_program();
    assert_eq!(env.launcher.program(), None);
    assert_eq!(env.open(ID_A, &running(&[])), unknown(CLAUDE_NOT_FOUND));
    assert_eq!(
        env.launcher.new_session(&env.project(), &[]),
        unknown(CLAUDE_NOT_FOUND)
    );
    assert!(env.sessions().is_empty());
    // A session started for ID_A a moment ago is still attached to.
    let sleeper = ["/bin/sleep".to_string(), "600".to_string()];
    env.server
        .tmux()
        .create_owned_session(&name("pult-1"), &env.project(), &sleeper, Some(ID_A))
        .unwrap();
    assert_eq!(env.open(ID_A, &running(&[])), attach(name("pult-1"), false));
    env.finish();
}
