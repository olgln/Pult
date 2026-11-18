//! The world of the session tests: a private tmux server, a temp home with a project
//! folder, and a mock window whose launcher starts a stand-in for `claude` (or nothing).

use std::path::{Path, PathBuf};
use std::time::Duration;

use serde_json::{Value, json};
use tauri::Manager;
use tauri::test::MockRuntime;
use tauri::webview::WebviewWindow;

use pult_core::testing::{PrivateServer, all_gone};

use super::super::terminal::terminal_open;
use super::{invoke, window_with};
use crate::app::launcher_for;
use crate::sessions::SessionFeed;
use crate::terminal::{Attach, Terminals};
use crate::test_support::{Messages, TempHome, recording_channel};

pub(super) const ID_A: &str = "aaaaaaaa-0000-4000-8000-000000000001";
pub(super) const ID_B: &str = "bbbbbbbb-0000-4000-8000-000000000002";
/// How long a test waits for tmux or the stand-in.
pub(super) const WAIT: Duration = Duration::from_secs(5);

/// A private tmux server, a temp home with a project folder, and a window whose launcher
/// starts a stand-in for `claude` (or nothing, without one).
pub(super) struct Setup {
    pub(super) server: PrivateServer,
    pub(super) home: TempHome,
    pub(super) app: tauri::App<MockRuntime>,
    pub(super) w: WebviewWindow<MockRuntime>,
}

impl Setup {
    pub(super) fn new(with_claude: bool) -> Self {
        let server = PrivateServer::start();
        let home = TempHome::empty();
        std::fs::create_dir_all(home.path().join("project")).unwrap();
        let claude = with_claude.then(|| home.stand_in_claude());
        let tmux = server.tmux().clone();
        let (app, w) = window_with(
            Attach {
                tmux: tmux.clone(),
                home: home.path().to_path_buf(),
            },
            launcher_for(tmux.clone(), claude.as_deref()),
            SessionFeed::new(home.paths(), Some(tmux)),
        );
        Setup {
            server,
            home,
            app,
            w,
        }
    }

    pub(super) fn project(&self) -> PathBuf {
        self.home.path().join("project")
    }

    pub(super) fn open(&self, id: &str) -> Value {
        invoke(&self.w, "session_open", json!({ "id": id })).expect("session_open")
    }

    pub(super) fn new_session(&self, cwd: &Path, extra: &[&str]) -> Value {
        let args = json!({ "cwd": cwd, "extra": extra });
        invoke(&self.w, "session_new", args).expect("session_new")
    }

    pub(super) fn sessions(&self) -> Vec<String> {
        let list = self.server.tmux().list_sessions().unwrap();
        list.into_iter().map(|s| s.name).collect()
    }

    pub(super) fn pane_text(&self, session: &str) -> String {
        let target = format!("={session}:");
        self.server.query(&["capture-pane", "-p", "-t", &target])
    }

    /// Opens a terminal on `session` with a recording channel, as the UI's call would.
    pub(super) fn terminal(&self, session: &str) -> (u32, Messages) {
        let (channel, messages) = recording_channel();
        let id = terminal_open(
            self.app.state(),
            self.app.state(),
            session.into(),
            80,
            24,
            channel,
        )
        .expect("terminal_open");
        (id, messages)
    }

    /// Closes every terminal, kills the private server and checks that every stand-in
    /// it ran is gone.
    pub(super) fn finish(self) {
        let Setup {
            server, home, app, ..
        } = self;
        app.state::<Terminals>().close_all();
        let pids = home.stand_in_pids();
        drop(server);
        assert!(all_gone(&pids), "a stand-in still runs: {pids:?}");
    }
}

pub(super) fn attached(session: &str, started: bool) -> Value {
    json!({ "result": "attach", "tmuxSession": session, "started": started })
}

pub(super) fn unknown(message: &str) -> Value {
    json!({ "result": "unknown", "message": message })
}
