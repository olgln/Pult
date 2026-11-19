//! The [`Tmux`] handle: which binary and which server, how a command's argument vector is
//! built and run, what can go wrong, and where the binary is found.

use std::ffi::OsStr;
use std::fmt;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

use super::name::is_safe_name;

/// Where tmux is looked for when it is not in `PATH` (an app started from Finder gets a
/// minimal `PATH` without Homebrew).
pub(super) const FALLBACK_DIRS: [&str; 3] = ["/opt/homebrew/bin", "/usr/local/bin", "/usr/bin"];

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

/// Finds the tmux binary: first in the given `PATH`, then in the usual install folders.
pub fn locate(path_var: Option<&OsStr>) -> Option<PathBuf> {
    let from_path = path_var.into_iter().flat_map(std::env::split_paths);
    let fallback = FALLBACK_DIRS.iter().map(PathBuf::from);
    from_path
        .chain(fallback)
        .map(|dir| dir.join("tmux"))
        .find(|candidate| is_executable(candidate))
}

/// Whether `path` is a file with an execute bit (symlinks are followed).
pub(crate) fn is_executable(path: &Path) -> bool {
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
    pub(super) fn argv(&self, args: &[&str]) -> Vec<String> {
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
    pub(super) fn run_ok(&self, args: &[&str]) -> Result<String, TmuxError> {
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
}
