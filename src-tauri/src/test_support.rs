//! Helpers shared by the app's tests.

use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use pult_core::model::Session;
use pult_core::registry::{ProcessStart, ProcessTable, SystemProcesses};
use pult_core::snapshot::Paths;
use tauri::ipc::{Channel, InvokeResponseBody};

use crate::commands::EXIT_MESSAGE;
use crate::pty::PtyEvent;
use crate::sessions::Subscriber;

/// Sleeps 10 ms; false once `deadline` has passed.
fn wait_a_little(deadline: Instant) -> bool {
    std::thread::sleep(Duration::from_millis(10));
    Instant::now() < deadline
}

/// A temporary home folder, removed when dropped. Never the real home.
pub struct TempHome {
    dir: PathBuf,
}

static HOMES: AtomicUsize = AtomicUsize::new(0);

/// The synthetic fixtures of `pult-core`.
const FIXTURES: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../crates/core/tests/fixtures");

/// The folder the `basic` fixture transcript names; replaced by a real one per test.
const FIXTURE_CWD: &str = "/home/dev/acme-api";

/// The project folder the fixture transcripts are copied into.
pub const PROJECT: &str = "-tmp-example-project";

impl TempHome {
    pub fn empty() -> Self {
        let n = HOMES.fetch_add(1, Ordering::SeqCst);
        let dir = std::env::temp_dir().join(format!("pult-app-home-{}-{n}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).expect("create a temp home");
        TempHome { dir }
    }

    /// A home with two fixture transcripts, a dead registry entry and files that are not
    /// registry entries (a `.key` file, a note).
    pub fn with_fixtures() -> Self {
        let home = Self::empty();
        let paths = home.paths();
        let project = paths.projects_dir.join(PROJECT);
        fs::create_dir_all(&project).unwrap();
        fs::create_dir_all(&paths.registry_dir).unwrap();
        for name in ["basic", "renamed"] {
            let from = Path::new(FIXTURES).join(format!("transcripts/{name}.jsonl"));
            fs::copy(from, project.join(format!("{name}.jsonl"))).unwrap();
        }
        // 4242 has a 2023 start time: dead whichever process holds that pid now.
        for name in ["4242.json", "4242.0123456789abcdef.key", "notes.json"] {
            let from = Path::new(FIXTURES).join("registry").join(name);
            fs::copy(from, paths.registry_dir.join(name)).unwrap();
        }
        home
    }

    pub fn path(&self) -> &Path {
        &self.dir
    }

    pub fn paths(&self) -> Paths {
        Paths::from_home(&self.dir)
    }

    /// Writes the registry entry of this test process (alive, so it stays in the list)
    /// running conversation `id`; a later call replaces it.
    pub fn add_live_entry(&self, id: &str) {
        let pid = std::process::id();
        let entry = format!(
            r#"{{"pid":{pid},"sessionId":"{id}","cwd":"/tmp/example-project","kind":"interactive","status":"idle"}}"#
        );
        fs::write(self.paths().registry_dir.join(format!("{pid}.json")), entry).unwrap();
    }

    /// A history file for conversation `id` (the `basic` fixture) whose folder is `cwd`.
    pub fn add_history(&self, id: &str, cwd: &Path) {
        let from = Path::new(FIXTURES).join("transcripts/basic.jsonl");
        let text = fs::read_to_string(from).unwrap();
        let text = text.replace(FIXTURE_CWD, cwd.to_str().unwrap());
        let project = self.paths().projects_dir.join(PROJECT);
        fs::create_dir_all(&project).unwrap();
        fs::write(project.join(format!("{id}.jsonl")), text).unwrap();
    }

    /// A registry entry saying this test process (really alive, with its real start time)
    /// runs conversation `id` in a plain terminal, outside tmux.
    pub fn add_entry_outside_tmux(&self, id: &str) {
        let pid = std::process::id();
        let out = std::process::Command::new("/bin/ps")
            .env("TZ", "UTC")
            .env("LC_ALL", "C")
            .args(["-o", "lstart=", "-p", &pid.to_string()])
            .output()
            .unwrap();
        let start = String::from_utf8_lossy(&out.stdout).trim().to_string();
        let entry = serde_json::json!({
            "pid": pid, "sessionId": id, "procStart": start, "cwd": "/tmp/example-project",
            "kind": "interactive", "status": "idle",
        });
        let dir = self.paths().registry_dir;
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join(format!("{pid}.json")), entry.to_string()).unwrap();
    }

    /// A harmless stand-in for `claude`: it records its pid in `stand-in-runs/`, prints
    /// `stand-in <args>`, then echoes its input (`cat`) until the tmux server is killed.
    pub fn stand_in_claude(&self) -> PathBuf {
        use std::os::unix::fs::PermissionsExt;
        let runs = self.dir.join("stand-in-runs");
        fs::create_dir_all(&runs).unwrap();
        let script = format!(
            "#!/bin/sh\necho $$ > '{runs}'/$$\necho \"stand-in $*\"\nexec /bin/cat\n",
            runs = runs.display()
        );
        let program = self.dir.join("bin").join("claude");
        fs::create_dir_all(program.parent().unwrap()).unwrap();
        fs::write(&program, script).unwrap();
        fs::set_permissions(&program, fs::Permissions::from_mode(0o755)).unwrap();
        program
    }

    /// The pids of every stand-in run so far.
    pub fn stand_in_pids(&self) -> Vec<u32> {
        let Ok(dir) = fs::read_dir(self.dir.join("stand-in-runs")) else {
            return Vec::new();
        };
        dir.flatten()
            .filter_map(|e| e.file_name().to_str()?.parse().ok())
            .collect()
    }

    /// Waits up to 5 s until none of `pids` runs any more; true when all are gone.
    pub fn all_gone(pids: &[u32]) -> bool {
        let gone = || {
            pids.iter()
                .all(|&pid| SystemProcesses.start_time(pid) == ProcessStart::Missing)
        };
        let deadline = Instant::now() + Duration::from_secs(5);
        while !gone() && wait_a_little(deadline) {}
        gone()
    }

    /// Renames the `basic` conversation by appending a `custom-title` record.
    pub fn append_to_transcript(&self) {
        let n = HOMES.fetch_add(1, Ordering::SeqCst);
        let file = self.paths().projects_dir.join(PROJECT).join("basic.jsonl");
        let mut f = fs::OpenOptions::new().append(true).open(file).unwrap();
        writeln!(
            f,
            r#"{{"type":"custom-title","customTitle":"Renamed {n}"}}"#
        )
        .unwrap();
    }

    /// Touches files that cannot change the list: a `.key` file and a subagent transcript.
    pub fn touch_irrelevant(&self) {
        let paths = self.paths();
        fs::write(paths.registry_dir.join("4243.feedface.key"), "synthetic").unwrap();
        let deep = paths
            .projects_dir
            .join(PROJECT)
            .join("basic")
            .join("subagents");
        fs::create_dir_all(&deep).unwrap();
        fs::write(deep.join("agent-1.jsonl"), "{}\n").unwrap();
    }
}

impl Drop for TempHome {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.dir);
    }
}

/// Every list a subscriber received.
#[derive(Clone, Default)]
pub struct Lists(Arc<Mutex<Vec<Vec<Session>>>>);

impl Lists {
    pub fn len(&self) -> usize {
        self.0.lock().unwrap().len()
    }

    pub fn last(&self) -> Vec<Session> {
        self.0.lock().unwrap().last().cloned().unwrap_or_default()
    }

    /// The session ids of the last list.
    pub fn ids(&self) -> Vec<String> {
        self.last().into_iter().map(|s| s.id).collect()
    }

    pub fn push(&self, list: Vec<Session>) {
        self.0.lock().unwrap().push(list);
    }

    /// Waits up to 5 s for `n` lists.
    pub fn wait_for(&self, n: usize) -> bool {
        let deadline = Instant::now() + Duration::from_secs(5);
        while self.len() < n && wait_a_little(deadline) {}
        self.len() >= n
    }
}

/// A subscriber that records every list it gets.
pub fn recording_subscriber() -> (Subscriber, Lists) {
    let lists = Lists::default();
    let sink = lists.clone();
    let subscriber: Subscriber = Box::new(move |list: &[Session]| {
        sink.push(list.to_vec());
        true
    });
    (subscriber, lists)
}

/// A sink that records every event; `text()` is all output so far.
#[derive(Clone, Default)]
pub struct Recorder(Arc<Mutex<Vec<PtyEvent>>>);

impl Recorder {
    pub fn sink(&self) -> impl FnMut(PtyEvent) + Send + 'static {
        let events = self.0.clone();
        move |e| events.lock().unwrap().push(e)
    }

    pub fn text(&self) -> String {
        let events = self.0.lock().unwrap();
        let bytes: Vec<u8> = events
            .iter()
            .filter_map(|e| match e {
                PtyEvent::Data(d) => Some(d.clone()),
                PtyEvent::Exit => None,
            })
            .flatten()
            .collect();
        String::from_utf8_lossy(&bytes).into_owned()
    }

    pub fn exited(&self) -> bool {
        self.0.lock().unwrap().last() == Some(&PtyEvent::Exit)
    }

    pub fn wait_for(&self, what: impl Fn(&Recorder) -> bool) -> bool {
        let deadline = Instant::now() + Duration::from_secs(5);
        std::iter::repeat_with(|| what(self) || !wait_a_little(deadline)).any(|done| done)
            && what(self)
    }
}

/// Every message a terminal channel received.
pub type Messages = Arc<Mutex<Vec<InvokeResponseBody>>>;

/// A channel that records what it is sent, as the UI's `onData` would receive it.
pub fn recording_channel() -> (Channel<InvokeResponseBody>, Messages) {
    let messages: Messages = Arc::default();
    let sink = messages.clone();
    let channel = Channel::new(move |body| {
        sink.lock().unwrap().push(body);
        Ok(())
    });
    (channel, messages)
}

/// All raw output a channel received, as text.
pub fn output(messages: &Messages) -> String {
    let bytes: Vec<u8> = messages
        .lock()
        .unwrap()
        .iter()
        .filter_map(|m| match m {
            InvokeResponseBody::Raw(b) => Some(b.clone()),
            InvokeResponseBody::Json(_) => None,
        })
        .flatten()
        .collect();
    String::from_utf8_lossy(&bytes).into_owned()
}

/// Whether the last message was the exit message.
pub fn exited(messages: &Messages) -> bool {
    matches!(
        messages.lock().unwrap().last(),
        Some(InvokeResponseBody::Json(j)) if j == EXIT_MESSAGE
    )
}
