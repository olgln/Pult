//! Carries out an open request. This is the only place in Pult that starts `claude`.
//!
//! The rule: **never a second copy.** There must never be two `claude` processes for one
//! conversation, so nothing is started unless every check agrees that nothing runs it:
//!
//! 1. A fresh snapshot and [`open_action`] must say [`OpenAction::Start`].
//! 2. Startup-window guard: a `claude` started a moment ago is not in the registry yet. Every
//!    owned session started to resume a conversation carries its id in [`RESUME_OPTION`]; if
//!    one carries this id and no live row shows that its pane moved on to another
//!    conversation, it is attached to instead of starting again.
//! 3. A second fresh snapshot must still say `Start` ([`recheck`]).
//! 4. The folder must exist; the command is an argument vector, never a shell string.
//!
//! Only new owned sessions (`pult-<n>` plus the owned option) are ever created; no tmux
//! session is killed, renamed or changed here.
//!
//! [`RESUME_OPTION`]: crate::tmux::RESUME_OPTION

use std::ffi::OsStr;
use std::path::{Path, PathBuf};

use serde::{Serialize, Serializer};

use crate::log::log;
use crate::model::{Session, SessionLiveness};
use crate::open::{OpenAction, new_session_argv, open_action, recheck, start_argv};
use crate::registry::ProcessTable;
use crate::snapshot::Snapshotter;
use crate::tmux::{SessionInfo, SessionName, Tmux, TmuxError, next_owned_name};

/// The program started for a conversation.
pub const DEFAULT_PROGRAM: &str = "claude";

/// How many `pult-<n>` names are tried when a name is taken between listing and creating.
const NAME_ATTEMPTS: usize = 3;

/// The script that runs a lone program when tmux would otherwise hand a one-word command to
/// the user's shell: the program arrives as `$0`, so its path is data, never parsed.
const EXEC_LONE_PROGRAM: &str = "exec \"$0\"";

/// Shown when no `claude` program was found at startup.
pub const CLAUDE_NOT_FOUND: &str = "The claude command was not found.";

/// The result of an open request. As JSON (for the UI) it is tagged by `result`:
/// `{"result":"attach","tmuxSession":"pult-3","started":true}`,
/// `{"result":"elsewhere","message":"…"}` or `{"result":"unknown","message":"…"}`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(
    tag = "result",
    rename_all = "snake_case",
    rename_all_fields = "camelCase"
)]
pub enum Opened {
    /// Attach the terminal to this tmux session; `started` when it was just created.
    Attach {
        #[serde(serialize_with = "session_name_text")]
        tmux_session: SessionName,
        started: bool,
    },
    /// The session runs outside Pult's reach; show the message.
    Elsewhere { message: String },
    /// Nothing was done; show why.
    Unknown { message: String },
}

fn session_name_text<S: Serializer>(name: &SessionName, s: S) -> Result<S::Ok, S::Error> {
    s.serialize_str(name.as_str())
}

/// Finds the `claude` program for an app that may have been started from Finder with a
/// minimal `PATH`: the first executable among `claude` in each absolute `PATH` entry, then
/// the usual install places under `home`, then Homebrew's and `/usr/local`'s.
pub fn locate_claude(path_var: Option<&OsStr>, home: &Path) -> Option<PathBuf> {
    first_executable(claude_candidates(path_var, home))
}

/// Every place [`locate_claude`] looks, in order.
pub fn claude_candidates(path_var: Option<&OsStr>, home: &Path) -> Vec<PathBuf> {
    let from_path = path_var
        .into_iter()
        .flat_map(std::env::split_paths)
        .filter(|dir| dir.is_absolute())
        .map(|dir| dir.join(DEFAULT_PROGRAM));
    let usual = [
        home.join(".local/bin/claude"),
        home.join(".claude/local/claude"),
        PathBuf::from("/opt/homebrew/bin/claude"),
        PathBuf::from("/usr/local/bin/claude"),
    ];
    from_path.chain(usual).collect()
}

/// The first candidate that is a file with an execute bit (symlinks are followed).
fn first_executable(candidates: impl IntoIterator<Item = PathBuf>) -> Option<PathBuf> {
    use std::os::unix::fs::PermissionsExt;
    candidates.into_iter().find(|path| {
        path.metadata()
            .is_ok_and(|m| m.is_file() && m.permissions().mode() & 0o111 != 0)
    })
}

fn unknown(message: impl Into<String>) -> Opened {
    Opened::Unknown {
        message: message.into(),
    }
}

fn attach(tmux_session: SessionName, started: bool) -> Opened {
    Opened::Attach {
        tmux_session,
        started,
    }
}

/// Starts or finds the tmux session of a conversation.
#[derive(Debug, Clone)]
pub struct Launcher {
    tmux: Tmux,
    /// `None` when no `claude` was found: sessions that run can still be attached to, but
    /// nothing is started.
    program: Option<String>,
}

impl Launcher {
    /// A launcher that starts [`DEFAULT_PROGRAM`] on this tmux server.
    pub fn new(tmux: Tmux) -> Self {
        Launcher {
            tmux,
            program: Some(DEFAULT_PROGRAM.to_string()),
        }
    }

    /// The same launcher starting another program (a stand-in in tests). `None` when the
    /// program is empty or starts with `-`, which could be read as an option.
    pub fn with_program(self, program: &str) -> Option<Self> {
        if program.is_empty() || program.starts_with('-') {
            return None;
        }
        Some(Launcher {
            program: Some(program.to_string()),
            ..self
        })
    }

    /// The same launcher with no program to start: every start answers
    /// [`CLAUDE_NOT_FOUND`]; attaching to running sessions still works.
    pub fn without_program(self) -> Self {
        Launcher {
            program: None,
            ..self
        }
    }

    /// The program started for a conversation, `None` when there is none.
    pub fn program(&self) -> Option<&str> {
        self.program.as_deref()
    }

    /// Click on a session row.
    pub fn open(
        &self,
        session_id: &str,
        snap: &mut Snapshotter,
        procs: &impl ProcessTable,
    ) -> Opened {
        let rows = snap.snapshot(procs);
        let Some(row) = find(&rows, session_id) else {
            return unknown("This session is not in the list any more.");
        };
        match open_action(row) {
            OpenAction::Start { session_id, cwd } => {
                self.start(&session_id, &cwd, &rows, snap, procs)
            }
            other => self.settle(&other),
        }
    }

    /// "New session" in a folder, with optional extra `claude` flags.
    pub fn new_session(&self, cwd: &Path, extra: &[String]) -> Opened {
        let argv = new_session_argv(extra).ok_or(
            "These flags would resume an existing conversation; open it from the list instead.",
        );
        self.launch(cwd, argv, None)
    }

    /// Steps 2–4 of the module doc for a row that said `Start`.
    fn start(
        &self,
        id: &str,
        cwd: &Path,
        rows: &[Session],
        snap: &mut Snapshotter,
        procs: &impl ProcessTable,
    ) -> Opened {
        match self.just_started(id, rows) {
            Ok(Some(session)) => return attach(session, false),
            Ok(None) => {}
            Err(err) => return unknown(format!("Cannot list the tmux sessions: {err}")),
        }
        let before = OpenAction::Start {
            session_id: id.to_string(),
            cwd: cwd.to_path_buf(),
        };
        let fresh = snap.snapshot(procs);
        match recheck(&before, find(&fresh, id)) {
            OpenAction::Start { session_id, cwd } => {
                let argv = start_argv(&session_id).ok_or("Its session id is not a plain id.");
                self.launch(&cwd, argv, Some(&session_id))
            }
            other => self.settle(&other),
        }
    }

    /// The startup-window guard: an owned session started to resume `id` whose pane has not
    /// moved on to another conversation (no live row of another id in it).
    fn just_started(&self, id: &str, rows: &[Session]) -> Result<Option<SessionName>, TmuxError> {
        let tags = self.tmux.resume_tags()?;
        Ok(tags
            .into_iter()
            .find(|tag| tag.session_id == id && !moved_on(&tag.session, id, rows))
            .map(|tag| tag.session))
    }

    /// Maps a decision that starts nothing.
    fn settle(&self, action: &OpenAction) -> Opened {
        match action {
            OpenAction::Attach { tmux_session } => self.attach_existing(tmux_session),
            OpenAction::Elsewhere { reason } => Opened::Elsewhere {
                message: reason.message().to_string(),
            },
            _ => unknown(action.message().unwrap_or_default()),
        }
    }

    /// Attaches only to a session tmux still has.
    fn attach_existing(&self, session: &SessionName) -> Opened {
        match self.tmux.has_session(session) {
            Ok(true) => attach(session.clone(), false),
            Ok(false) => unknown(format!("Its tmux session {session} is gone.")),
            Err(err) => unknown(format!("Cannot check its tmux session: {err}")),
        }
    }

    /// Checks the folder and the command, then creates a new owned session.
    fn launch(
        &self,
        cwd: &Path,
        argv: Result<Vec<String>, &str>,
        resume_id: Option<&str>,
    ) -> Opened {
        if !cwd.is_absolute() || !cwd.is_dir() {
            return unknown(format!(
                "The project folder {} does not exist.",
                cwd.display()
            ));
        }
        let argv = match argv {
            Ok(argv) => argv,
            Err(why) => return unknown(why),
        };
        let Some(command) = self.command(argv) else {
            return unknown(CLAUDE_NOT_FOUND);
        };
        match self.tmux.list_sessions() {
            Ok(existing) => self.create(&existing, cwd, &command, resume_id),
            Err(err) => unknown(format!("Cannot list the tmux sessions: {err}")),
        }
    }

    /// Creates the session under the next free name, trying the next one when tmux says a
    /// name was taken since `existing` was listed.
    fn create(
        &self,
        existing: &[SessionInfo],
        cwd: &Path,
        command: &[String],
        resume_id: Option<&str>,
    ) -> Opened {
        let mut taken = existing.to_vec();
        for _ in 0..NAME_ATTEMPTS {
            let name = next_owned_name(&taken);
            let created = self
                .tmux
                .create_owned_session_with_resume(&name, cwd, command, resume_id);
            match created {
                Ok(()) => {
                    log_start(&name, resume_id);
                    return attach(name, true);
                }
                Err(err) if is_duplicate(&err) => taken.push(SessionInfo {
                    name: name.to_string(),
                    attached: 0,
                    owned_option: false,
                }),
                Err(err) => return unknown(format!("Cannot start the tmux session: {err}")),
            }
        }
        unknown("No free tmux session name was found; try again.")
    }

    /// The tmux command for `argv` with the configured program as `argv[0]`. tmux runs a
    /// one-word command through its default shell, which would parse the program path, so a
    /// lone program becomes `/bin/sh -c 'exec "$0"' <program>`; longer commands are
    /// executed directly. `None` without a program.
    fn command(&self, argv: Vec<String>) -> Option<Vec<String>> {
        let program = self.program.as_deref()?;
        let mut words = vec![program.to_string()];
        words.extend(argv.into_iter().skip(1));
        if words.len() > 1 {
            return Some(words);
        }
        Some(
            ["/bin/sh", "-c", EXEC_LONE_PROGRAM, program]
                .map(String::from)
                .to_vec(),
        )
    }
}

fn find<'a>(rows: &'a [Session], id: &str) -> Option<&'a Session> {
    rows.iter().find(|row| row.id == id)
}

/// Whether a live row of another conversation runs in `session`.
fn moved_on(session: &SessionName, id: &str, rows: &[Session]) -> bool {
    rows.iter().any(|row| {
        row.id != id
            && row.liveness == SessionLiveness::Alive
            && row.tmux_session.as_deref() == Some(session.as_str())
    })
}

fn is_duplicate(err: &TmuxError) -> bool {
    matches!(err, TmuxError::Failed { stderr, .. } if stderr.contains("duplicate session"))
}

fn log_start(name: &SessionName, resume_id: Option<&str>) {
    match resume_id {
        Some(id) => log(format!(
            "started tmux session {name} resuming conversation {id}"
        )),
        None => log(format!(
            "started tmux session {name} for a new conversation"
        )),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::registry::{ProcessStart, StartTime, SystemProcesses};
    use crate::snapshot::Paths;
    use crate::testing::PrivateServer;
    use std::cell::Cell;
    use std::collections::HashMap;
    use std::fs;
    use std::path::PathBuf;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::time::Duration;

    const BASIC: &str = include_str!("../tests/fixtures/transcripts/basic.jsonl");
    /// The folder the fixture transcript names; replaced by a real folder per test.
    const FIXTURE_CWD: &str = "/home/dev/acme-api";
    const ID_A: &str = "aaaaaaaa-0000-4000-8000-000000000001";
    const ID_B: &str = "bbbbbbbb-0000-4000-8000-000000000002";
    const PROC_START: &str = "Tue Nov 14 22:13:20 2023";
    const WAIT: Duration = Duration::from_secs(5);

    static COUNTER: AtomicUsize = AtomicUsize::new(0);

    /// A temp folder removed when dropped.
    struct TempDir(PathBuf);

    impl Drop for TempDir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    /// One run of the stand-in program, as it recorded itself.
    #[derive(Debug)]
    struct Run {
        pid: u32,
        cwd: PathBuf,
        args: Vec<String>,
    }

    /// A temp home, a project folder, a stand-in `claude` and a private tmux server.
    struct Env {
        server: PrivateServer,
        snap: Snapshotter,
        launcher: Launcher,
        root: TempDir,
    }

    impl Env {
        fn new() -> Self {
            let n = COUNTER.fetch_add(1, Ordering::SeqCst);
            let root =
                std::env::temp_dir().join(format!("pult-launcher-{}-{n}", std::process::id()));
            let _ = fs::remove_dir_all(&root);
            fs::create_dir_all(root.join("project")).unwrap();
            let server = PrivateServer::start();
            let snap = Snapshotter::new(
                Paths::from_home(&root.join("home")),
                Some(server.tmux().clone()),
            );
            let program = write_stand_in(&root);
            let launcher = Launcher::new(server.tmux().clone())
                .with_program(program.to_str().unwrap())
                .unwrap();
            Env {
                server,
                snap,
                launcher,
                root: TempDir(root),
            }
        }

        fn project(&self) -> PathBuf {
            self.root.0.join("project")
        }

        fn paths(&self) -> Paths {
            Paths::from_home(&self.root.0.join("home"))
        }

        /// A history file for `id` whose folder is `cwd`.
        fn history(&self, id: &str, cwd: &Path) {
            let dir = self.paths().projects_dir.join("-tmp-project");
            fs::create_dir_all(&dir).unwrap();
            let text = BASIC.replace(FIXTURE_CWD, cwd.to_str().unwrap());
            fs::write(dir.join(format!("{id}.jsonl")), text).unwrap();
        }

        /// A registry file `<pid>.json`.
        fn registry(&self, pid: u32, entry: &serde_json::Value) {
            let dir = self.paths().registry_dir;
            fs::create_dir_all(&dir).unwrap();
            fs::write(dir.join(format!("{pid}.json")), entry.to_string()).unwrap();
        }

        fn open(&mut self, id: &str, procs: &impl ProcessTable) -> Opened {
            self.launcher.open(id, &mut self.snap, procs)
        }

        fn sessions(&self) -> Vec<String> {
            let list = self.server.tmux().list_sessions().unwrap();
            list.into_iter().map(|s| s.name).collect()
        }

        fn option(&self, session: &str, option: &str) -> String {
            let target = format!("={session}:");
            self.server
                .query(&["show-options", "-v", "-t", &target, option])
        }

        fn pane(&self, session: &str, format: &str) -> String {
            let target = format!("={session}:");
            self.server
                .query(&["display-message", "-p", "-t", &target, format])
        }

        /// Waits until the stand-in recorded `count` runs, and returns them.
        fn runs(&self, count: usize) -> Vec<Run> {
            let log = self.root.0.join("runs");
            let ready = self
                .server
                .wait_until(WAIT, || read_runs(&log).len() >= count);
            assert!(ready, "the stand-in did not run {count} time(s)");
            read_runs(&log)
        }

        /// Ends the test: the private server is killed and every stand-in is gone.
        fn finish(self) {
            let runs = read_runs(&self.root.0.join("runs"));
            let Env { server, root, .. } = self;
            drop(server);
            let gone = |pid| SystemProcesses.start_time(pid) == ProcessStart::Missing;
            for run in runs {
                let deadline = std::time::Instant::now() + WAIT;
                while !gone(run.pid) && std::time::Instant::now() < deadline {
                    std::thread::sleep(Duration::from_millis(20));
                }
                assert!(gone(run.pid), "stand-in {} is still running", run.pid);
            }
            drop(root);
        }
    }

    /// A stand-in for `claude` in a folder whose name has shell metacharacters: it records
    /// its pid, folder and arguments in `runs/<pid>` (written whole, then renamed), then
    /// waits.
    fn write_stand_in(root: &Path) -> PathBuf {
        use std::os::unix::fs::PermissionsExt;
        let dir = root.join("bin $HOME;x 'q'");
        fs::create_dir_all(&dir).unwrap();
        let runs = root.join("runs");
        fs::create_dir_all(&runs).unwrap();
        let script = format!(
            "#!/bin/sh\nout='{runs}'/$$\n\
             {{ echo \"$$\"; pwd -P; for a in \"$@\"; do echo \"arg:$a\"; done; }} > \"$out.tmp\"\n\
             mv \"$out.tmp\" \"$out\"\nexec /bin/sleep 600\n",
            runs = runs.display()
        );
        let program = dir.join("claude");
        fs::write(&program, script).unwrap();
        fs::set_permissions(&program, fs::Permissions::from_mode(0o755)).unwrap();
        program
    }

    /// The finished runs in `dir`, by pid.
    fn read_runs(dir: &Path) -> Vec<Run> {
        let mut runs: Vec<Run> = fs::read_dir(dir)
            .unwrap()
            .flatten()
            .map(|item| item.path())
            .filter(|path| path.extension().is_none())
            .map(|path| read_run(&fs::read_to_string(path).unwrap()))
            .collect();
        runs.sort_by_key(|run| run.pid);
        runs
    }

    fn read_run(text: &str) -> Run {
        let lines: Vec<&str> = text.lines().collect();
        Run {
            pid: lines[0].parse().unwrap(),
            cwd: PathBuf::from(lines[1]),
            args: lines[2..]
                .iter()
                .map(|a| a.strip_prefix("arg:").unwrap().to_string())
                .collect(),
        }
    }

    /// A registry entry for `id`; `tmux` is `session:@w.%p` or absent.
    fn entry(pid: u32, id: &str, kind: &str, tmux: Option<&str>) -> serde_json::Value {
        let mut value = serde_json::json!({
            "pid": pid,
            "sessionId": id,
            "procStart": PROC_START,
            "kind": kind,
            "status": "idle",
            "updatedAt": 1_700_000_500_000u64,
        });
        if let Some(tmux) = tmux {
            value["tmux"] = tmux.into();
        }
        value
    }

    /// A process table where exactly the listed pids run, started at [`PROC_START`].
    struct Running(HashMap<u32, ProcessStart>);

    fn running(pids: &[u32]) -> Running {
        let at = ProcessStart::At(StartTime::parse_lstart(PROC_START).unwrap());
        Running(pids.iter().map(|&pid| (pid, at)).collect())
    }

    impl ProcessTable for Running {
        fn start_time(&self, pid: u32) -> ProcessStart {
            self.0.get(&pid).copied().unwrap_or(ProcessStart::Missing)
        }
    }

    fn name(text: &str) -> SessionName {
        SessionName::new(text).unwrap()
    }

    fn started(session: &str) -> Opened {
        attach(name(session), true)
    }

    fn is_unknown(opened: &Opened) -> bool {
        matches!(opened, Opened::Unknown { .. })
    }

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
    fn a_second_open_right_away_attaches_to_the_same_session() {
        let mut env = Env::new();
        env.history(ID_A, &env.project());
        assert_eq!(env.open(ID_A, &running(&[])), started("pult-1"));
        // The registry has not seen the new process yet: the guard attaches.
        assert_eq!(env.open(ID_A, &running(&[])), attach(name("pult-1"), false));
        assert_eq!(env.sessions(), ["pult-1"]);

        // Once the registry reports it there, the row itself says attach.
        env.registry(
            7001,
            &entry(7001, ID_A, "interactive", Some("pult-1:@1.%1")),
        );
        let opened = env.open(ID_A, &running(&[7001]));
        assert_eq!(opened, attach(name("pult-1"), false));
        assert_eq!(env.sessions(), ["pult-1"]);
        assert_eq!(env.runs(1).len(), 1);
        env.finish();
    }

    #[test]
    fn the_guard_ignores_a_session_whose_pane_moved_on() {
        let mut env = Env::new();
        env.history(ID_A, &env.project());
        assert_eq!(env.open(ID_A, &running(&[])), started("pult-1"));
        // The pane of pult-1 now runs another conversation.
        env.registry(
            7002,
            &entry(7002, ID_B, "interactive", Some("pult-1:@1.%1")),
        );
        assert_eq!(env.open(ID_A, &running(&[7002])), started("pult-2"));
        assert_eq!(env.sessions(), ["pult-1", "pult-2"]);
        assert_eq!(env.runs(2).len(), 2);
        env.finish();
    }

    #[test]
    fn a_session_alive_in_tmux_is_attached_without_starting() {
        let mut env = Env::new();
        env.history(ID_A, &env.project());
        env.server
            .query(&["new-session", "-d", "-s", "work", "/bin/sleep", "600"]);
        env.registry(4242, &entry(4242, ID_A, "interactive", Some("work:@1.%1")));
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
        env.registry(4242, &entry(4242, ID_A, "interactive", None));
        env.registry(4243, &entry(4243, ID_B, "bg", None));
        let procs = running(&[4242, 4243]);
        for (id, reason) in [
            (ID_A, crate::open::ElsewhereReason::OtherTerminal),
            (ID_B, crate::open::ElsewhereReason::BackgroundJob),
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
        env.registry(4242, &no_start);
        // ID_B: two live processes claim it.
        env.registry(4243, &entry(4243, ID_B, "interactive", None));
        env.registry(4244, &entry(4244, ID_B, "interactive", None));
        let procs = running(&[4242, 4243, 4244]);
        for id in [ID_A, ID_B] {
            let opened = env.open(id, &procs);
            assert!(is_unknown(&opened), "{id}: {opened:?}");
        }
        assert!(env.sessions().is_empty());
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
        let missing = env.root.0.join("gone");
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
        table: Running,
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
        env.registry(5001, &entry(5001, ID_B, "interactive", None));
        let procs = AppearsLater {
            registry_dir: env.paths().registry_dir,
            id: ID_A,
            written: Cell::new(false),
            table: running(&[5001, 5002]),
        };
        let message = crate::open::ElsewhereReason::OtherTerminal
            .message()
            .to_string();
        assert_eq!(env.open(ID_A, &procs), Opened::Elsewhere { message });
        assert!(env.sessions().is_empty());
        env.finish();
    }

    #[test]
    fn a_name_taken_in_a_race_moves_on_to_the_next_name() {
        let env = Env::new();
        let tmux = env.server.tmux();
        let sleeper = ["/bin/sleep".to_string(), "600".to_string()];
        tmux.create_owned_session(&name("pult-1"), &env.project(), &sleeper)
            .unwrap();
        // The list was read before pult-1 appeared.
        let command = env
            .launcher
            .command(vec!["claude".into(), "-p".into()])
            .unwrap();
        let opened = env.launcher.create(&[], &env.project(), &command, None);
        assert_eq!(opened, started("pult-2"));
        assert_eq!(env.runs(1)[0].args, ["-p"]);

        tmux.create_owned_session(&name("pult-3"), &env.project(), &sleeper)
            .unwrap();
        let stale = [SessionInfo {
            name: "pult-1".into(),
            attached: 0,
            owned_option: true,
        }];
        // pult-2 and pult-3 are taken, pult-4 is the third try.
        let opened = env.launcher.create(&stale, &env.project(), &command, None);
        assert_eq!(opened, started("pult-4"));
        // Every try collides: nothing is started.
        let opened = env.launcher.create(&stale, &env.project(), &sleeper, None);
        assert!(is_unknown(&opened), "{opened:?}");
        assert_eq!(env.sessions(), ["pult-1", "pult-2", "pult-3", "pult-4"]);
        env.finish();
    }

    #[test]
    fn a_new_session_runs_the_program_with_the_extra_flags() {
        let env = Env::new();
        let extra = ["--model".to_string(), "opus".to_string()];
        assert_eq!(
            env.launcher.new_session(&env.project(), &extra),
            started("pult-1")
        );
        let runs = env.runs(1);
        assert_eq!(runs[0].args, extra);
        assert_eq!(runs[0].cwd, env.project().canonicalize().unwrap());
        assert_eq!(env.option("pult-1", "@pult_owned"), "1");
        assert_eq!(env.option("pult-1", "@pult_resume"), "");
        env.finish();
    }

    #[test]
    fn a_new_session_without_flags_runs_the_bare_program_safely() {
        let env = Env::new();
        // The stand-in's folder name holds `$`, `;`, quotes and a space.
        assert_eq!(
            env.launcher.new_session(&env.project(), &[]),
            started("pult-1")
        );
        assert!(env.runs(1)[0].args.is_empty());
        assert_eq!(env.sessions(), ["pult-1"]);
        env.finish();
    }

    #[test]
    fn a_new_session_needs_an_existing_folder() {
        let env = Env::new();
        let file = env.root.0.join("a-file");
        fs::write(&file, "").unwrap();
        for cwd in [env.root.0.join("gone"), file, PathBuf::from("project")] {
            let opened = env.launcher.new_session(&cwd, &[]);
            assert!(is_unknown(&opened), "{cwd:?}: {opened:?}");
        }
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
        let mut snap = Snapshotter::new(env.paths(), Some(tmux));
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
    fn a_lone_program_is_never_parsed_by_a_shell() {
        let launcher = Launcher::new(Tmux::new("tmux"));
        assert_eq!(
            launcher.command(vec!["claude".into()]).unwrap(),
            ["/bin/sh", "-c", "exec \"$0\"", "claude"]
        );
        assert_eq!(
            launcher
                .command(vec!["claude".into(), "--resume".into(), ID_A.into()])
                .unwrap(),
            ["claude", "--resume", ID_A]
        );
        let odd = launcher.with_program("/opt/a b;$x/claude").unwrap();
        assert_eq!(
            odd.command(vec!["claude".into()]).unwrap(),
            ["/bin/sh", "-c", "exec \"$0\"", "/opt/a b;$x/claude"]
        );
    }

    #[test]
    fn a_program_that_reads_as_an_option_is_refused() {
        let launcher = Launcher::new(Tmux::new("tmux"));
        assert!(launcher.clone().with_program("").is_none());
        assert!(launcher.with_program("-c").is_none());
    }
    #[test]
    fn opened_serializes_as_tagged_json() {
        let json = |o: &Opened| serde_json::to_value(o).unwrap();
        assert_eq!(
            json(&started("pult-3")),
            serde_json::json!({"result": "attach", "tmuxSession": "pult-3", "started": true})
        );
        assert_eq!(
            json(&Opened::Elsewhere {
                message: "m".into()
            }),
            serde_json::json!({"result": "elsewhere", "message": "m"})
        );
        assert_eq!(
            json(&unknown("why")),
            serde_json::json!({"result": "unknown", "message": "why"})
        );
    }

    #[test]
    fn without_a_program_nothing_starts_but_running_sessions_attach() {
        let mut env = Env::new();
        env.history(ID_A, &env.project());
        assert_eq!(
            env.launcher.program().map(Path::new),
            Some(env.root.0.join("bin $HOME;x 'q'/claude").as_path())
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
            .create_owned_session_with_resume(&name("pult-1"), &env.project(), &sleeper, Some(ID_A))
            .unwrap();
        assert_eq!(env.open(ID_A, &running(&[])), attach(name("pult-1"), false));
        env.finish();
    }

    #[test]
    fn claude_is_looked_for_in_path_then_the_usual_places() {
        let path = std::env::join_paths(["/a/bin", "relative/bin", "", "/b"]).unwrap();
        let home = Path::new("/h");
        let expected: Vec<PathBuf> = [
            "/a/bin/claude",
            "/b/claude",
            "/h/.local/bin/claude",
            "/h/.claude/local/claude",
            "/opt/homebrew/bin/claude",
            "/usr/local/bin/claude",
        ]
        .iter()
        .map(PathBuf::from)
        .collect();
        assert_eq!(claude_candidates(Some(&path), home), expected);
        assert_eq!(claude_candidates(None, home), expected[2..]);
    }

    #[test]
    fn the_first_executable_candidate_wins() {
        use std::os::unix::fs::PermissionsExt;
        let n = COUNTER.fetch_add(1, Ordering::SeqCst);
        let root =
            TempDir(std::env::temp_dir().join(format!("pult-locate-{}-{n}", std::process::id())));
        let _ = fs::remove_dir_all(&root.0);
        let (plain, folder, exe, later) = (
            root.0.join("one"),
            root.0.join("two"),
            root.0.join("three"),
            root.0.join("four"),
        );
        for dir in [&plain, &folder, &exe, &later] {
            fs::create_dir_all(dir).unwrap();
        }
        // Not executable; a folder named claude; then two executables.
        fs::write(plain.join("claude"), "").unwrap();
        fs::create_dir_all(folder.join("claude")).unwrap();
        for dir in [&exe, &later] {
            fs::write(dir.join("claude"), "#!/bin/sh\n").unwrap();
            fs::set_permissions(dir.join("claude"), fs::Permissions::from_mode(0o755)).unwrap();
        }
        let path = std::env::join_paths([&plain, &folder, &exe, &later]).unwrap();
        assert_eq!(
            locate_claude(Some(&path), &root.0),
            Some(exe.join("claude"))
        );
        let none = [
            plain.join("claude"),
            folder.join("claude"),
            root.0.join("gone"),
        ];
        assert_eq!(first_executable(none), None);
        assert_eq!(
            first_executable([root.0.join("gone"), later.join("claude")]),
            Some(later.join("claude"))
        );
    }
}
