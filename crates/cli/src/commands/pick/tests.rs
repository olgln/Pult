//! Tests for `pult pick` through the command line with scripted keys: a fake home, a private
//! tmux server with a stand-in `claude`, the final attach to a recording stand-in tmux. These
//! run over plain streams; [`terminal`] runs them on a terminal driven by a stand-in `stty`.

mod terminal;

use std::fs;
use std::path::PathBuf;
use std::process::ExitCode;
use std::time::Duration;

use pult_core::testing::{
    FakeHome, FakeProcesses, PrivateServer, StandIn, all_gone, registry_entry, started_at,
};

use crate::context::Context;
use crate::picker::render::HEADER;
use crate::test_support::{Broken, FakeTmux, ctx, run_in, run_with, tmux_ctx};

const ID: &str = "aaaaaaaa-0000-4000-8000-000000000001";
const PROC_START: &str = "Tue Nov 14 22:13:20 2023";

/// A home with a project folder (the current folder), a stand-in `claude`, a started
/// private server and a recording tmux in front of it.
struct World {
    home: FakeHome,
    project: PathBuf,
    stand_in: StandIn,
    server: PrivateServer,
    fake: FakeTmux,
}

impl World {
    fn new() -> Self {
        let home = FakeHome::new("cli-pick");
        let project = home.path().join("project");
        fs::create_dir_all(&project).unwrap();
        let stand_in = StandIn::in_dir(home.path());
        stand_in.install();
        let server = PrivateServer::start();
        // Starts the private server with its own config before the fake tmux talks to it.
        server.query(&["new-session", "-d", "-s", "keep", "/bin/sleep", "600"]);
        let fake = FakeTmux::in_front_of(&server);
        World {
            home,
            project,
            stand_in,
            server,
            fake,
        }
    }

    fn ctx(&self) -> Context<FakeProcesses> {
        Context {
            cwd: Some(self.project.clone()),
            claude: Some(self.stand_in.program().to_path_buf()),
            ..tmux_ctx(self.home.path(), &self.server, &self.fake)
        }
    }

    fn sessions(&self) -> String {
        self.server
            .query(&["list-sessions", "-F", "#{session_name}"])
    }

    /// Ends the test: the private server is killed and every stand-in is gone.
    fn finish(self) {
        let pids = self.stand_in.pids();
        drop(self.server);
        assert!(all_gone(&pids), "a stand-in still runs: {pids:?}");
    }
}

#[test]
fn new_session_here_starts_claude_in_this_folder_and_attaches() {
    let world = World::new();
    let (code, out, err) = run_with(&world.ctx(), &["pick"], &mut &b"\r"[..]);
    assert_eq!((code, err.as_str()), (ExitCode::SUCCESS, ""));
    assert!(out.contains(HEADER));
    let calls = world.fake.calls();
    assert_eq!(calls.len(), 1);
    assert_eq!(
        calls[0].args[2..],
        ["-u", "attach-session", "-t", "=pult-1"]
    );
    let ran = world
        .server
        .wait_until(Duration::from_secs(5), || world.stand_in.runs().len() == 1);
    assert!(ran, "the stand-in did not run");
    let run = &world.stand_in.runs()[0];
    assert!(run.args.is_empty(), "{:?}", run.args);
    assert_eq!(run.cwd, fs::canonicalize(&world.project).unwrap());
    world.finish();
}

#[test]
fn a_running_session_is_attached_to_without_starting() {
    let world = World::new();
    world.home.add_history(ID, &world.project);
    world
        .server
        .query(&["new-session", "-d", "-s", "work", "/bin/sleep", "600"]);
    let place = world.server.query(&[
        "display-message",
        "-p",
        "-t",
        "=work:",
        "#{session_name}:#{window_id}.#{pane_id}",
    ]);
    let mut entry = registry_entry(4242, ID);
    entry["procStart"] = PROC_START.into();
    entry["tmux"] = place.into();
    world.home.add_registry_entry(&entry);
    let ctx = Context {
        procs: FakeProcesses::new([(4242, started_at(PROC_START))]),
        ..world.ctx()
    };
    // Down to the session of this folder, then Enter.
    let (code, _, err) = run_with(&ctx, &["pick"], &mut &b"\x1b[B\r"[..]);
    assert_eq!((code, err.as_str()), (ExitCode::SUCCESS, ""));
    let calls = world.fake.calls();
    assert_eq!(calls.len(), 1);
    assert_eq!(calls[0].args[2..], ["-u", "attach-session", "-t", "=work"]);
    assert_eq!(world.sessions(), "keep\nwork");
    assert!(world.stand_in.runs().is_empty());
    world.finish();
}

#[test]
fn cancelling_starts_nothing() {
    let world = World::new();
    for keys in [&b"\x1b"[..], b"\x03", b"", b"zz\r\x1b\x1b"] {
        let (code, out, err) = run_with(&world.ctx(), &["pick"], &mut &keys[..]);
        assert_eq!((code, err.as_str()), (ExitCode::SUCCESS, ""), "{keys:?}");
        assert!(out.contains(HEADER));
    }
    // `pult` alone is the same picker.
    let (code, out, err) = run_with(&world.ctx(), &[], &mut &b"\x1b"[..]);
    assert_eq!((code, err.as_str()), (ExitCode::SUCCESS, ""));
    assert!(out.contains(HEADER));
    assert!(world.fake.calls().is_empty());
    assert_eq!(world.sessions(), "keep");
    assert!(world.stand_in.runs().is_empty());
    world.finish();
}

#[test]
fn a_picker_that_cannot_be_drawn_starts_nothing() {
    let world = World::new();
    let (mut out, mut err) = (Broken, Vec::new());
    let args = crate::test_support::args(&["pick"]);
    let code = crate::run::run(&args, &world.ctx(), &mut &b"\r"[..], &mut out, &mut err);
    assert_eq!(code, ExitCode::FAILURE);
    assert_eq!(
        String::from_utf8(err).unwrap(),
        "pult: Cannot show the picker: broken pipe. Use 'pult list' and 'pult attach'.\n"
    );
    assert!(world.fake.calls().is_empty());
    world.finish();
}

#[test]
fn without_home_tmux_or_a_current_folder_nothing_is_shown() {
    let home = FakeHome::new("cli-pick-bare");
    let (code, out, err) = run_in(None, &["pick"]);
    assert_eq!((code, out.as_str()), (ExitCode::FAILURE, ""));
    assert_eq!(err, "pult: HOME is not set\n");
    let (code, out, err) = run_in(Some(home.path()), &["pick"]);
    assert_eq!((code, out.as_str()), (ExitCode::FAILURE, ""));
    assert_eq!(err, "pult: tmux not found. Install it: brew install tmux\n");
    let fake = FakeTmux::exiting(0);
    let no_cwd = Context {
        tmux: Some(fake.tmux()),
        ..ctx(Some(home.path()))
    };
    let (code, out, err) = run_with(&no_cwd, &["pick"], &mut &b"\r"[..]);
    assert_eq!((code, out.as_str()), (ExitCode::FAILURE, ""));
    assert_eq!(err, "pult: Cannot read the current folder.\n");
    assert!(fake.calls().is_empty());
}
