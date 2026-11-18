//! tmux, driven with argument vectors only (never shell strings).
//!
//! Every call goes through a [`Tmux`] handle. A handle names the server: the user's default
//! server, or a private one (`-L <socket>`) so tests never touch the user's sessions.
//! Targets always use tmux's exact-match form (`=name`), because a bare `-t pult` would also
//! match `pult-dev` by prefix.
//!
//! Pult owns a session only when its name has the [`OWNED_PREFIX`] **and** it carries the
//! [`OWNED_OPTION`] (PLAN §5.1). Owned sessions get `status off` and `window-size latest`;
//! the user's `~/.tmux.conf` is never edited.

use std::ffi::OsStr;
use std::fmt;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

/// Name prefix of the sessions Pult starts: `pult-1`, `pult-2`, …
pub const OWNED_PREFIX: &str = "pult-";
/// The user option Pult sets on its own sessions.
pub const OWNED_OPTION: &str = "@pult_owned";
/// The user option on an owned session started to resume a conversation: its id. Only the
/// launcher's startup guard reads it; which conversation a pane runs comes from the registry.
pub const RESUME_OPTION: &str = "@pult_resume";
/// The longest session or socket name Pult accepts.
pub const MAX_NAME_LEN: usize = 64;

/// Where tmux is looked for when it is not in `PATH` (an app started from Finder gets a
/// minimal `PATH` without Homebrew).
const FALLBACK_DIRS: [&str; 3] = ["/opt/homebrew/bin", "/usr/local/bin", "/usr/bin"];

/// Environment variables removed from every tmux call: inside a tmux pane they would make
/// tmux pick the current session as the default target or refuse to attach ("nested").
pub const NESTING_VARS: [&str; 2] = ["TMUX", "TMUX_PANE"];

/// What went wrong talking to tmux.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TmuxError {
    /// A session name Pult refuses to pass to tmux.
    InvalidName(String),
    /// A socket name Pult refuses to pass to tmux.
    InvalidSocket(String),
    /// A working directory that is not valid UTF-8.
    InvalidPath(PathBuf),
    /// tmux could not be started at all.
    Spawn(String),
    /// tmux ran and reported an error.
    Failed { command: String, stderr: String },
}

impl fmt::Display for TmuxError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            TmuxError::InvalidName(name) => write!(f, "invalid tmux session name {name:?}"),
            TmuxError::InvalidSocket(name) => write!(f, "invalid tmux socket name {name:?}"),
            TmuxError::InvalidPath(path) => write!(f, "path is not UTF-8: {}", path.display()),
            TmuxError::Spawn(e) => write!(f, "could not run tmux: {e}"),
            TmuxError::Failed { command, stderr } => {
                write!(f, "tmux {command} failed: {}", stderr.trim())
            }
        }
    }
}

impl std::error::Error for TmuxError {}

/// True for names made of ASCII letters, digits, `-`, `_` and the `extra` characters, that
/// do not start with `-` and are at most [`MAX_NAME_LEN`] long.
fn is_safe_name(name: &str, extra: &[char]) -> bool {
    !name.is_empty()
        && name.len() <= MAX_NAME_LEN
        && !name.starts_with('-')
        && name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_' || extra.contains(&c))
}

/// A session name that is safe to pass to tmux: ASCII letters, digits, `-` and `_`.
/// tmux itself forbids `:` and `.`; the rest is kept out so a name can never be read as
/// a flag, a target prefix (`$`, `@`, `%`, `=`) or a format.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct SessionName(String);

impl SessionName {
    pub fn new(name: &str) -> Result<Self, TmuxError> {
        if is_safe_name(name, &[]) {
            Ok(SessionName(name.to_string()))
        } else {
            Err(TmuxError::InvalidName(name.to_string()))
        }
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// The exact-match target for `-t`, e.g. `=pult-1`.
    pub fn target(&self) -> String {
        format!("={}", self.0)
    }

    /// The exact-match target of the session's current window, e.g. `=pult-1:`; needed by
    /// `set-option`, which does not accept a bare `=name`.
    pub fn window_target(&self) -> String {
        format!("={}:", self.0)
    }
}

impl fmt::Display for SessionName {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// One line of `list-sessions`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SessionInfo {
    pub name: String,
    /// Number of attached clients.
    pub attached: u32,
    /// Whether [`OWNED_OPTION`] is set to `1`.
    pub owned_option: bool,
}

impl SessionInfo {
    /// Pult manages (may kill) only sessions with both the prefix and the option.
    pub fn is_owned(&self) -> bool {
        self.owned_option && self.name.starts_with(OWNED_PREFIX)
    }
}

/// The `list-sessions` format: name, attached clients, owned option, tab-separated.
pub const LIST_FORMAT: &str = "#{session_name}\t#{session_attached}\t#{@pult_owned}";

/// Parses `list-sessions -F LIST_FORMAT` output. Lines that do not fit are skipped.
pub fn parse_sessions(output: &str) -> Vec<SessionInfo> {
    output
        .lines()
        .filter_map(|line| {
            let mut fields = line.split('\t');
            let name = fields.next().filter(|n| !n.is_empty())?;
            let attached = fields.next()?.parse().ok()?;
            let owned_option = fields.next()? == "1";
            fields.next().is_none().then(|| SessionInfo {
                name: name.to_string(),
                attached,
                owned_option,
            })
        })
        .collect()
}

/// An owned session tagged with [`RESUME_OPTION`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResumeTag {
    pub session: SessionName,
    /// The conversation id the session was started to resume.
    pub session_id: String,
}

/// The format of [`Tmux::resume_tags`]: name, owned option, resume option, tab-separated.
pub const RESUME_FORMAT: &str = "#{session_name}\t#{@pult_owned}\t#{@pult_resume}";

/// Parses `list-sessions -F RESUME_FORMAT` output. Only owned sessions (prefix and option)
/// with a safe name and a non-empty resume id are kept; other lines are skipped.
pub fn parse_resume_tags(output: &str) -> Vec<ResumeTag> {
    output
        .lines()
        .filter_map(|line| {
            let [name, owned, id] = line.split('\t').collect::<Vec<_>>()[..] else {
                return None;
            };
            if owned != "1" || !name.starts_with(OWNED_PREFIX) || id.is_empty() {
                return None;
            }
            Some(ResumeTag {
                session: SessionName::new(name).ok()?,
                session_id: id.to_string(),
            })
        })
        .collect()
}

/// The next free `pult-<n>` name: one more than the highest number in use, from 1.
pub fn next_owned_name(existing: &[SessionInfo]) -> SessionName {
    let highest = existing
        .iter()
        .filter_map(|s| s.name.strip_prefix(OWNED_PREFIX)?.parse::<u64>().ok())
        .max()
        .unwrap_or(0);
    SessionName(format!("{OWNED_PREFIX}{}", highest + 1))
}

/// True when tmux's stderr only says that no server is running (no sessions at all).
pub fn is_no_server(stderr: &str) -> bool {
    stderr.starts_with("no server running") || stderr.starts_with("error connecting to")
}

/// Finds the tmux binary: first in the given `PATH`, then in the usual install folders.
pub fn locate(path_var: Option<&OsStr>) -> Option<PathBuf> {
    let from_path = path_var.into_iter().flat_map(std::env::split_paths);
    let fallback = FALLBACK_DIRS.iter().map(PathBuf::from);
    from_path
        .chain(fallback)
        .map(|dir| dir.join("tmux"))
        .find(|candidate| is_executable(candidate))
}

fn is_executable(path: &Path) -> bool {
    use std::os::unix::fs::PermissionsExt;
    path.metadata()
        .is_ok_and(|m| m.is_file() && m.permissions().mode() & 0o111 != 0)
}

/// A tmux server to talk to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Tmux {
    program: PathBuf,
    socket: Option<String>,
    config: Option<PathBuf>,
}

impl Tmux {
    /// The user's default tmux server, using the given tmux binary.
    pub fn new(program: impl Into<PathBuf>) -> Self {
        Tmux {
            program: program.into(),
            socket: None,
            config: None,
        }
    }

    /// The same binary, talking to the private server `-L <socket>` instead.
    pub fn with_socket(self, socket: &str) -> Result<Self, TmuxError> {
        if !is_safe_name(socket, &['.']) {
            return Err(TmuxError::InvalidSocket(socket.to_string()));
        }
        Ok(Tmux {
            socket: Some(socket.to_string()),
            ..self
        })
    }

    /// Starts a new server with this config file (`-f`) instead of `~/.tmux.conf`. Only
    /// matters for the call that starts the server; used by tests.
    pub fn with_config(self, path: impl Into<PathBuf>) -> Self {
        Tmux {
            config: Some(path.into()),
            ..self
        }
    }

    pub fn program(&self) -> &Path {
        &self.program
    }

    pub fn socket(&self) -> Option<&str> {
        self.socket.as_deref()
    }

    /// The full argument vector for a tmux command, program first.
    pub fn argv(&self, args: &[&str]) -> Vec<String> {
        let mut argv = vec![self.program.to_string_lossy().into_owned()];
        if let Some(socket) = &self.socket {
            argv.extend(["-L".to_string(), socket.clone()]);
        }
        if let Some(config) = &self.config {
            argv.extend(["-f".to_string(), config.to_string_lossy().into_owned()]);
        }
        argv.extend(args.iter().map(|a| a.to_string()));
        argv
    }

    /// Runs a tmux command and returns its output, whatever the exit status.
    pub fn run(&self, args: &[&str]) -> Result<Output, TmuxError> {
        let argv = self.argv(args);
        let mut command = Command::new(&argv[0]);
        command.args(&argv[1..]).stdin(Stdio::null());
        for var in NESTING_VARS {
            command.env_remove(var);
        }
        command
            .output()
            .map_err(|e| TmuxError::Spawn(e.to_string()))
    }

    /// Runs a tmux command that must succeed; returns its stdout.
    fn run_ok(&self, args: &[&str]) -> Result<String, TmuxError> {
        let out = self.run(args)?;
        if out.status.success() {
            Ok(String::from_utf8_lossy(&out.stdout).into_owned())
        } else {
            Err(TmuxError::Failed {
                command: args.first().copied().unwrap_or_default().to_string(),
                stderr: String::from_utf8_lossy(&out.stderr).into_owned(),
            })
        }
    }

    /// `list-sessions -F format`; empty output when no server is running.
    fn list(&self, format: &str) -> Result<String, TmuxError> {
        match self.run_ok(&["list-sessions", "-F", format]) {
            Err(TmuxError::Failed { stderr, .. }) if is_no_server(&stderr) => Ok(String::new()),
            other => other,
        }
    }

    /// Every session of this server; empty when no server is running.
    pub fn list_sessions(&self) -> Result<Vec<SessionInfo>, TmuxError> {
        self.list(LIST_FORMAT).map(|out| parse_sessions(&out))
    }

    /// The owned sessions tagged with [`RESUME_OPTION`]; empty when no server is running.
    pub fn resume_tags(&self) -> Result<Vec<ResumeTag>, TmuxError> {
        self.list(RESUME_FORMAT).map(|out| parse_resume_tags(&out))
    }

    /// Whether a session with exactly this name exists.
    pub fn has_session(&self, name: &SessionName) -> Result<bool, TmuxError> {
        let out = self.run(&["has-session", "-t", &name.target()])?;
        Ok(out.status.success())
    }

    /// The arguments that create an owned session, detached, in `cwd`, and set its options
    /// in the same tmux call (so it is never visible without the owned flag).
    ///
    /// An empty `command` runs the user's default shell. Note tmux's rule: a command of
    /// exactly one word is run through `sh -c`; two or more words are executed directly.
    pub fn create_args(
        name: &SessionName,
        cwd: &Path,
        command: &[String],
    ) -> Result<Vec<String>, TmuxError> {
        Self::create_args_with_resume(name, cwd, command, None)
    }

    /// [`Tmux::create_args`], also setting [`RESUME_OPTION`] to `resume_id` when given, in
    /// the same tmux call.
    pub fn create_args_with_resume(
        name: &SessionName,
        cwd: &Path,
        command: &[String],
        resume_id: Option<&str>,
    ) -> Result<Vec<String>, TmuxError> {
        let cwd = cwd
            .to_str()
            .ok_or_else(|| TmuxError::InvalidPath(cwd.to_path_buf()))?;
        let window = name.window_target();
        let mut args: Vec<String> = ["new-session", "-d", "-s", name.as_str(), "-c", cwd]
            .map(String::from)
            .to_vec();
        args.extend(command.iter().cloned());
        let owned = ["set-option", "-t", &window, OWNED_OPTION, "1"];
        let resume = resume_id.map(|id| ["set-option", "-t", &window, RESUME_OPTION, id]);
        let status = ["set-option", "-t", &window, "status", "off"];
        let size = ["set-option", "-w", "-t", &window, "window-size", "latest"];
        let options = [
            Some(&owned[..]),
            resume.as_ref().map(|r| &r[..]),
            Some(&status),
            Some(&size),
        ];
        for option in options.into_iter().flatten() {
            args.push(";".to_string());
            args.extend(option.iter().map(|a| a.to_string()));
        }
        Ok(args)
    }

    /// Creates an owned session (see [`Tmux::create_args`]).
    pub fn create_owned_session(
        &self,
        name: &SessionName,
        cwd: &Path,
        command: &[String],
    ) -> Result<(), TmuxError> {
        self.create_owned_session_with_resume(name, cwd, command, None)
    }

    /// Creates an owned session, tagged with `resume_id` when given (see
    /// [`Tmux::create_args_with_resume`]).
    pub fn create_owned_session_with_resume(
        &self,
        name: &SessionName,
        cwd: &Path,
        command: &[String],
        resume_id: Option<&str>,
    ) -> Result<(), TmuxError> {
        let args = Self::create_args_with_resume(name, cwd, command, resume_id)?;
        let args: Vec<&str> = args.iter().map(String::as_str).collect();
        self.run_ok(&args).map(drop)
    }

    /// The argument vector that attaches a terminal to the session, program first. `-u`
    /// keeps UTF-8 output even when the app was started without a UTF-8 locale.
    pub fn attach_argv(&self, name: &SessionName) -> Vec<String> {
        self.argv(&["-u", "attach-session", "-t", &name.target()])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn name(s: &str) -> SessionName {
        SessionName::new(s).unwrap()
    }

    #[test]
    fn accepts_plain_session_names() {
        for ok in [
            "pult-1",
            "pult-dev",
            "claude",
            "a",
            "A_b-9",
            &"x".repeat(64),
        ] {
            assert_eq!(SessionName::new(ok).unwrap().as_str(), ok);
        }
    }

    #[test]
    fn rejects_unsafe_session_names() {
        let long = "x".repeat(65);
        for bad in [
            "", "-t", "a:b", "a.b", "a b", "=a", "$1", "@1", "%1", "#{x}", "a;b", "имя", &long,
        ] {
            assert_eq!(
                SessionName::new(bad),
                Err(TmuxError::InvalidName(bad.to_string())),
                "{bad:?}"
            );
        }
    }

    #[test]
    fn targets_are_exact_matches() {
        let n = name("pult-dev");
        assert_eq!(n.target(), "=pult-dev");
        assert_eq!(n.window_target(), "=pult-dev:");
        assert_eq!(n.to_string(), "pult-dev");
    }

    #[test]
    fn socket_names_are_validated() {
        let t = Tmux::new("tmux");
        assert!(t.clone().with_socket("pult-test-1.2").is_ok());
        for bad in ["", "-x", "a/b", "a b", "../x"] {
            assert_eq!(
                t.clone().with_socket(bad),
                Err(TmuxError::InvalidSocket(bad.to_string())),
                "{bad:?}"
            );
        }
    }

    #[test]
    fn argv_for_the_default_server() {
        let t = Tmux::new("/opt/x/tmux");
        assert_eq!(t.program(), Path::new("/opt/x/tmux"));
        assert_eq!(t.socket(), None);
        assert_eq!(t.argv(&["list-sessions"]), ["/opt/x/tmux", "list-sessions"]);
    }

    #[test]
    fn argv_for_a_private_server_with_a_config() {
        let t = Tmux::new("tmux")
            .with_socket("pult-test-7")
            .unwrap()
            .with_config("/dev/null");
        assert_eq!(t.socket(), Some("pult-test-7"));
        assert_eq!(
            t.argv(&["has-session", "-t", "=a"]),
            [
                "tmux",
                "-L",
                "pult-test-7",
                "-f",
                "/dev/null",
                "has-session",
                "-t",
                "=a"
            ]
        );
    }

    #[test]
    fn attach_argv_is_exact_and_utf8() {
        let t = Tmux::new("tmux").with_socket("s").unwrap();
        assert_eq!(
            t.attach_argv(&name("pult-dev")),
            ["tmux", "-L", "s", "-u", "attach-session", "-t", "=pult-dev"]
        );
    }

    #[test]
    fn create_args_set_the_owned_options_in_the_same_call() {
        let args = Tmux::create_args(&name("pult-3"), Path::new("/work/acme"), &[]).unwrap();
        assert_eq!(
            args,
            [
                "new-session",
                "-d",
                "-s",
                "pult-3",
                "-c",
                "/work/acme",
                ";",
                "set-option",
                "-t",
                "=pult-3:",
                "@pult_owned",
                "1",
                ";",
                "set-option",
                "-t",
                "=pult-3:",
                "status",
                "off",
                ";",
                "set-option",
                "-w",
                "-t",
                "=pult-3:",
                "window-size",
                "latest",
            ]
        );
    }

    #[test]
    fn create_args_with_resume_tag_the_session_in_the_same_call() {
        let n = name("pult-4");
        let args = Tmux::create_args_with_resume(&n, Path::new("/w"), &[], Some("abc-1")).unwrap();
        let plain = Tmux::create_args(&n, Path::new("/w"), &[]).unwrap();
        let tag = [";", "set-option", "-t", "=pult-4:", "@pult_resume", "abc-1"];
        assert_eq!(&args[12..18], tag);
        let mut without = args.clone();
        without.drain(12..18);
        assert_eq!(without, plain);
    }

    #[test]
    fn parses_resume_tags_of_owned_sessions_only() {
        let out = "pult-1\t1\tabc-1\npult-2\t1\t\nwork\t1\tabc-2\npult-3\t\tabc-3\n\
                   pult-4\t1\tabc-4\textra\nbroken\npult-5\t1\tabc-5\n";
        let tag = |s: &str, id: &str| ResumeTag {
            session: name(s),
            session_id: id.to_string(),
        };
        assert_eq!(
            parse_resume_tags(out),
            [tag("pult-1", "abc-1"), tag("pult-5", "abc-5")]
        );
        assert!(parse_resume_tags("").is_empty());
    }

    #[test]
    fn create_args_pass_the_command_as_separate_words() {
        let cmd = [
            "claude".to_string(),
            "--resume".to_string(),
            "a b;c".to_string(),
        ];
        let args = Tmux::create_args(&name("pult-1"), Path::new("/w"), &cmd).unwrap();
        assert_eq!(&args[6..9], ["claude", "--resume", "a b;c"]);
        assert_eq!(args[9], ";");
    }

    #[test]
    fn create_args_reject_a_non_utf8_cwd() {
        use std::os::unix::ffi::OsStrExt;
        let cwd = Path::new(OsStr::from_bytes(b"/w/\xff"));
        assert_eq!(
            Tmux::create_args(&name("pult-1"), cwd, &[]),
            Err(TmuxError::InvalidPath(cwd.to_path_buf()))
        );
    }

    #[test]
    fn parses_list_sessions_output() {
        let out = "pult-1\t1\t1\nclaude\t0\t\npult-2\t0\t\nbroken line\nx\tnot-a-number\t1\n\
                   \t0\t1\ntoo\t1\t1\textra\n";
        assert_eq!(
            parse_sessions(out),
            [
                SessionInfo {
                    name: "pult-1".into(),
                    attached: 1,
                    owned_option: true
                },
                SessionInfo {
                    name: "claude".into(),
                    attached: 0,
                    owned_option: false
                },
                SessionInfo {
                    name: "pult-2".into(),
                    attached: 0,
                    owned_option: false
                },
            ]
        );
        assert!(parse_sessions("").is_empty());
    }

    fn info(name: &str, owned_option: bool) -> SessionInfo {
        SessionInfo {
            name: name.into(),
            attached: 0,
            owned_option,
        }
    }

    #[test]
    fn ownership_needs_the_prefix_and_the_option() {
        assert!(info("pult-1", true).is_owned());
        assert!(!info("pult-1", false).is_owned());
        assert!(!info("claude", true).is_owned());
        assert!(!info("claude", false).is_owned());
    }

    #[test]
    fn next_owned_name_counts_up_from_the_highest() {
        assert_eq!(next_owned_name(&[]).as_str(), "pult-1");
        let existing = [
            info("pult-2", true),
            info("pult-dev", true),
            info("claude", false),
            info("pult-10", false),
            info("pult-x3", true),
        ];
        assert_eq!(next_owned_name(&existing).as_str(), "pult-11");
    }

    #[test]
    fn recognises_no_server_messages() {
        assert!(is_no_server("no server running on /tmp/tmux-0/x\n"));
        assert!(is_no_server(
            "error connecting to /tmp/tmux-0/x (No such file or directory)\n"
        ));
        assert!(!is_no_server("can't find session: x\n"));
    }

    #[test]
    fn errors_explain_themselves() {
        assert_eq!(
            TmuxError::InvalidName("a b".into()).to_string(),
            "invalid tmux session name \"a b\""
        );
        assert_eq!(
            TmuxError::InvalidSocket("a/b".into()).to_string(),
            "invalid tmux socket name \"a/b\""
        );
        assert_eq!(
            TmuxError::InvalidPath("/w".into()).to_string(),
            "path is not UTF-8: /w"
        );
        assert_eq!(
            TmuxError::Spawn("not found".into()).to_string(),
            "could not run tmux: not found"
        );
        assert_eq!(
            TmuxError::Failed {
                command: "new-session".into(),
                stderr: "duplicate session: x\n".into()
            }
            .to_string(),
            "tmux new-session failed: duplicate session: x"
        );
    }

    #[test]
    fn a_missing_binary_is_a_spawn_error() {
        let t = Tmux::new("/nonexistent/tmux");
        assert!(matches!(t.list_sessions(), Err(TmuxError::Spawn(_))));
        assert!(matches!(t.resume_tags(), Err(TmuxError::Spawn(_))));
        assert!(matches!(
            t.has_session(&name("x")),
            Err(TmuxError::Spawn(_))
        ));
    }

    #[test]
    fn a_failing_binary_is_a_failed_error() {
        // `false` exits 1 with no output: not "no server", so list_sessions reports it.
        let t = Tmux::new("/usr/bin/false");
        assert_eq!(
            t.list_sessions(),
            Err(TmuxError::Failed {
                command: "list-sessions".into(),
                stderr: String::new()
            })
        );
        assert_eq!(t.has_session(&name("x")), Ok(false));
        assert!(t.run_ok(&[]).is_err());
    }

    #[test]
    fn locates_tmux_in_path_first() {
        let dir = std::env::temp_dir().join(format!("pult-locate-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let fake = dir.join("tmux");
        std::fs::write(&fake, "#!/bin/sh\n").unwrap();
        let path = std::env::join_paths([Path::new("/nonexistent"), &dir]).unwrap();
        // Not executable yet: skipped in favour of the fallback folders.
        assert_ne!(locate(Some(&path)), Some(fake.clone()));
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&fake, std::fs::Permissions::from_mode(0o755)).unwrap();
        assert_eq!(locate(Some(&path)), Some(fake));
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn falls_back_to_the_usual_folders() {
        let found = locate(None);
        let in_fallback = |p: &PathBuf| FALLBACK_DIRS.iter().any(|d| p.starts_with(d));
        assert!(found.as_ref().is_none_or(in_fallback));
        assert!(!is_executable(Path::new("/nonexistent/tmux")));
        assert!(!is_executable(Path::new("/usr/bin")));
    }
}
