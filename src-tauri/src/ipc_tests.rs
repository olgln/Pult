//! The invoke commands through Tauri's real IPC path (mock runtime, no window): command
//! names and argument names are the ones the UI sends (`ui/src/lib/terminal/backend.ts`).
//!
//! Every test uses a private tmux server, a temp home and, where something is started, a
//! stand-in for `claude`; nothing is left running.

use std::path::{Path, PathBuf};
use std::time::Duration;

use serde_json::{Value, json};
use tauri::Manager;
use tauri::ipc::{CallbackFn, InvokeBody};
use tauri::test::{
    INVOKE_KEY, MockRuntime, get_ipc_response, mock_builder, mock_context, noop_assets,
};
use tauri::webview::{InvokeRequest, WebviewWindow, WebviewWindowBuilder};

use pult_core::launcher::{CLAUDE_NOT_FOUND, Launcher};
use pult_core::open::ElsewhereReason;
use pult_core::testing::PrivateServer;
use pult_core::tmux::SessionName;

use crate::attach::{Attach, launcher_for};
use crate::commands;
use crate::sessions::SessionFeed;
use crate::terminals::Terminals;
use crate::test_support::{TempHome, exited, output, recording_channel};

const ID_A: &str = "aaaaaaaa-0000-4000-8000-000000000001";
const ID_B: &str = "bbbbbbbb-0000-4000-8000-000000000002";
const WAIT: Duration = Duration::from_secs(5);

fn window(attach: Attach) -> (tauri::App<MockRuntime>, WebviewWindow<MockRuntime>) {
    let launcher = launcher_for(attach.tmux.clone(), None);
    window_with(
        attach,
        launcher,
        SessionFeed::new(TempHome::empty().paths(), None),
    )
}

fn window_with(
    attach: Attach,
    launcher: Launcher,
    feed: SessionFeed,
) -> (tauri::App<MockRuntime>, WebviewWindow<MockRuntime>) {
    let app = mock_builder()
        .manage(attach)
        .manage(launcher)
        .manage(Terminals::default())
        .manage(feed)
        .invoke_handler(commands::handler())
        .build(mock_context(noop_assets()))
        .expect("mock app");
    let window = WebviewWindowBuilder::new(&app, "main", Default::default())
        .build()
        .expect("mock window");
    (app, window)
}

fn invoke(window: &WebviewWindow<MockRuntime>, cmd: &str, args: Value) -> Result<Value, Value> {
    let request = InvokeRequest {
        cmd: cmd.into(),
        callback: CallbackFn(0),
        error: CallbackFn(1),
        url: "tauri://localhost".parse().unwrap(),
        body: InvokeBody::Json(args),
        headers: Default::default(),
        invoke_key: INVOKE_KEY.to_string(),
    };
    get_ipc_response(window, request).map(|body| body.deserialize().unwrap())
}

#[test]
fn every_command_answers_over_ipc() {
    let server = PrivateServer::start();
    let (app, w) = window(Attach {
        tmux: server.tmux().clone(),
        home: server.dir().to_path_buf(),
    });
    assert_eq!(
        invoke(&w, "app_version", json!({})),
        Ok(json!(pult_core::version()))
    );

    server.query(&["new-session", "-d", "-s", "work", "/bin/sh"]);
    let id = invoke(
        &w,
        "terminal_open",
        json!({ "tmuxSession": "work", "cols": 80, "rows": 24, "onData": "__CHANNEL__:7" }),
    )
    .expect("terminal_open");
    let id = id.as_u64().expect("numeric id");
    assert_eq!(app.state::<Terminals>().len(), 1);
    assert_eq!(
        invoke(&w, "terminal_write", json!({ "id": id, "data": "true\r" })),
        Ok(Value::Null)
    );
    assert_eq!(
        invoke(
            &w,
            "terminal_resize",
            json!({ "id": id, "cols": 100, "rows": 30 })
        ),
        Ok(Value::Null)
    );
    assert_eq!(
        invoke(&w, "terminal_close", json!({ "id": id })),
        Ok(Value::Null)
    );
    assert_eq!(app.state::<Terminals>().len(), 0);

    assert_eq!(
        invoke(&w, "terminal_write", json!({ "id": id, "data": "x" })),
        Err(json!("the terminal is closed"))
    );
    let refused = invoke(&w, "open_link", json!({ "url": "file:///" })).unwrap_err();
    assert!(
        refused.as_str().unwrap().contains("not an http(s) link"),
        "{refused}"
    );
}

#[test]
fn unknown_commands_and_bad_arguments_are_refused() {
    let (_app, w) = window(Attach {
        tmux: pult_core::tmux::Tmux::new("/nonexistent/tmux"),
        home: "/".into(),
    });
    assert!(invoke(&w, "terminal_kill_all", json!({})).is_err());
    assert!(invoke(&w, "terminal_close", json!({})).is_err());
    assert!(invoke(&w, "terminal_open", json!({ "rows": 24 })).is_err());
    assert!(invoke(&w, "terminal_open", json!({ "cols": 80, "rows": 24 })).is_err());
    let no_session = json!({ "cols": 80, "rows": 24, "onData": "__CHANNEL__:7" });
    assert!(invoke(&w, "terminal_open", no_session).is_err());
    assert!(invoke(&w, "session_open", json!({})).is_err());
    assert!(invoke(&w, "session_open", json!({ "id": 7 })).is_err());
    assert!(invoke(&w, "session_new", json!({ "cwd": "/" })).is_err());
    assert!(invoke(&w, "session_new", json!({ "extra": [] })).is_err());
    assert!(invoke(&w, "open_link", json!({})).is_err());
    assert!(invoke(&w, "watch_sessions", json!({})).is_err());
    assert!(invoke(&w, "watch_sessions", json!({ "onChange": 7 })).is_err());
    assert!(invoke(&w, "terminal_open", json!({ "cols": 80 })).is_err());
    assert!(
        invoke(
            &w,
            "terminal_resize",
            json!({ "id": 1, "cols": -1, "rows": 1 })
        )
        .is_err()
    );
}

#[test]
fn watch_sessions_subscribes_the_channel_and_a_later_call_replaces_it() {
    let home = TempHome::with_fixtures();
    let feed = SessionFeed::new(home.paths(), None);
    let tmux = pult_core::tmux::Tmux::new("/nonexistent/tmux");
    let (_app, w) = window_with(
        Attach {
            tmux: tmux.clone(),
            home: "/".into(),
        },
        launcher_for(tmux, None),
        feed.clone(),
    );
    assert!(!feed.refresh(), "no subscriber before the call");
    assert_eq!(
        invoke(&w, "watch_sessions", json!({ "onChange": "__CHANNEL__:7" })),
        Ok(Value::Null)
    );
    assert!(!feed.refresh(), "unchanged since the first list");
    home.append_to_transcript();
    assert!(feed.refresh(), "a changed list goes to the channel");

    assert_eq!(
        invoke(&w, "watch_sessions", json!({ "onChange": "__CHANNEL__:8" })),
        Ok(Value::Null)
    );
    assert!(!feed.refresh());
}

/// A private tmux server, a temp home with a project folder, and a window whose launcher
/// starts a stand-in for `claude` (or nothing, without one).
struct Setup {
    server: PrivateServer,
    home: TempHome,
    app: tauri::App<MockRuntime>,
    w: WebviewWindow<MockRuntime>,
}

impl Setup {
    fn new(with_claude: bool) -> Self {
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

    fn project(&self) -> PathBuf {
        self.home.path().join("project")
    }

    fn open(&self, id: &str) -> Value {
        invoke(&self.w, "session_open", json!({ "id": id })).expect("session_open")
    }

    fn new_session(&self, cwd: &Path, extra: &[&str]) -> Value {
        let args = json!({ "cwd": cwd, "extra": extra });
        invoke(&self.w, "session_new", args).expect("session_new")
    }

    fn sessions(&self) -> Vec<String> {
        let list = self.server.tmux().list_sessions().unwrap();
        list.into_iter().map(|s| s.name).collect()
    }

    fn pane_text(&self, session: &str) -> String {
        let target = format!("={session}:");
        self.server.query(&["capture-pane", "-p", "-t", &target])
    }

    /// Opens a terminal on `session` with a recording channel, as the UI's call would.
    fn terminal(&self, session: &str) -> (u32, crate::test_support::Messages) {
        let (channel, messages) = recording_channel();
        let id = commands::terminal_open(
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
    fn finish(self) {
        let Setup {
            server, home, app, ..
        } = self;
        app.state::<Terminals>().close_all();
        let pids = home.stand_in_pids();
        drop(server);
        assert!(TempHome::all_gone(&pids), "a stand-in still runs: {pids:?}");
    }
}

fn attached(session: &str, started: bool) -> Value {
    json!({ "result": "attach", "tmuxSession": session, "started": started })
}

fn unknown(message: &str) -> Value {
    json!({ "result": "unknown", "message": message })
}

#[test]
fn session_open_resumes_once_and_its_terminal_shows_the_session() {
    let s = Setup::new(true);
    s.home.add_history(ID_A, &s.project());
    assert_eq!(s.open(ID_A), attached("pult-1", true));
    let resumed = format!("stand-in --resume {ID_A}");
    assert!(
        s.server
            .wait_until(WAIT, || s.pane_text("pult-1").contains(&resumed))
    );

    let (id, messages) = s.terminal("pult-1");
    assert!(
        s.server
            .wait_until(WAIT, || output(&messages).contains(&resumed))
    );
    commands::terminal_write(s.app.state(), id, "ping-1\r".into()).unwrap();
    assert!(
        s.server
            .wait_until(WAIT, || output(&messages).contains("ping-1"))
    );

    // A second click attaches to the same session; nothing new is started.
    assert_eq!(s.open(ID_A), attached("pult-1", false));
    assert_eq!(s.sessions(), ["pult-1"]);
    assert_eq!(s.home.stand_in_pids().len(), 1);

    commands::terminal_close(s.app.state(), id);
    assert!(exited(&messages));
    s.finish();
}

#[test]
fn session_open_reports_elsewhere_and_unknown_without_starting() {
    let s = Setup::new(true);
    s.home.add_history(ID_B, &s.project());
    s.home.add_entry_outside_tmux(ID_B);
    let message = ElsewhereReason::OtherTerminal.message();
    assert_eq!(
        s.open(ID_B),
        json!({ "result": "elsewhere", "message": message })
    );
    assert_eq!(
        s.open(ID_A),
        unknown("This session is not in the list any more.")
    );
    assert!(s.sessions().is_empty());
    s.finish();
}

#[test]
fn session_new_starts_in_a_folder_and_refuses_a_missing_one() {
    let s = Setup::new(true);
    assert_eq!(
        s.new_session(&s.project(), &["--model", "x"]),
        attached("pult-1", true)
    );
    assert!(s.server.wait_until(WAIT, || {
        s.pane_text("pult-1").contains("stand-in --model x")
    }));
    let gone = s.project().join("gone");
    let expected = format!("The project folder {} does not exist.", gone.display());
    assert_eq!(s.new_session(&gone, &[]), unknown(&expected));
    assert_eq!(s.sessions(), ["pult-1"]);
    s.finish();
}

#[test]
fn terminal_open_needs_an_existing_valid_session() {
    let s = Setup::new(false);
    let open = |name: &str| {
        let args =
            json!({ "tmuxSession": name, "cols": 80, "rows": 24, "onData": "__CHANNEL__:7" });
        invoke(&s.w, "terminal_open", args)
    };
    assert_eq!(
        open("pult-9"),
        Err(json!("The tmux session pult-9 does not exist."))
    );
    assert_eq!(
        open("=pult-9"),
        Err(json!("invalid tmux session name \"=pult-9\""))
    );
    assert!(open("a:b").is_err());
    assert_eq!(s.app.state::<Terminals>().len(), 0);
    assert!(s.sessions().is_empty(), "nothing is created");
    s.finish();
}

#[test]
fn two_terminals_are_open_at_once_and_each_gets_its_own_output() {
    let s = Setup::new(true);
    s.home.add_history(ID_A, &s.project());
    assert_eq!(s.open(ID_A), attached("pult-1", true));
    // An external session: attached to, never managed.
    s.server
        .query(&["new-session", "-d", "-s", "work", "/bin/cat"]);
    let (a, out_a) = s.terminal("pult-1");
    let (b, out_b) = s.terminal("work");
    assert_ne!(a, b);
    assert_eq!(s.app.state::<Terminals>().len(), 2);

    commands::terminal_write(s.app.state(), a, "to-a\r".into()).unwrap();
    commands::terminal_write(s.app.state(), b, "to-b\r".into()).unwrap();
    assert!(
        s.server
            .wait_until(WAIT, || output(&out_a).contains("to-a"))
    );
    assert!(
        s.server
            .wait_until(WAIT, || output(&out_b).contains("to-b"))
    );
    assert!(!output(&out_a).contains("to-b"));
    assert!(!output(&out_b).contains("to-a"));

    commands::terminal_close(s.app.state(), a);
    assert!(exited(&out_a));
    commands::terminal_write(s.app.state(), b, "still-b\r".into()).unwrap();
    assert!(
        s.server
            .wait_until(WAIT, || output(&out_b).contains("still-b"))
    );
    assert_eq!(s.sessions(), ["pult-1", "work"], "closing detaches only");
    s.finish();
}

#[test]
fn without_claude_nothing_starts_but_a_running_session_is_attached() {
    let s = Setup::new(false);
    s.home.add_history(ID_A, &s.project());
    assert_eq!(s.open(ID_A), unknown(CLAUDE_NOT_FOUND));
    assert_eq!(s.new_session(&s.project(), &[]), unknown(CLAUDE_NOT_FOUND));
    assert!(s.sessions().is_empty());

    // A session that resumes ID_A already runs: it is attached to.
    let sleeper = ["/bin/sleep".to_string(), "600".to_string()];
    let name = SessionName::new("pult-1").unwrap();
    s.server
        .tmux()
        .create_owned_session_with_resume(&name, &s.project(), &sleeper, Some(ID_A))
        .unwrap();
    assert_eq!(s.open(ID_A), attached("pult-1", false));
    let (_, messages) = s.terminal("pult-1");
    assert!(!exited(&messages));
    s.finish();
}
