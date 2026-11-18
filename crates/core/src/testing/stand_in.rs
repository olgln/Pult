//! A harmless stand-in for `claude`, so tests that start a session never run the real one.
//!
//! The stand-in lives in a folder whose name has shell metacharacters (`$`, `;`, quotes, a
//! space), so a test fails if its path is ever parsed by a shell. Each run records its pid,
//! folder and arguments in `stand-in-runs/<pid>` (written whole, then renamed), prints
//! `stand-in <args>`, then echoes its input (`cat`) until its tmux server is killed.

use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use crate::processes::{ProcessStart, ProcessTable, SystemProcesses};

/// How long [`all_gone`] waits.
const GONE_WAIT: Duration = Duration::from_secs(5);

/// A stand-in `claude` in a test folder.
#[derive(Debug, Clone)]
pub struct StandIn {
    program: PathBuf,
    runs: PathBuf,
}

/// One run of the stand-in, as it recorded itself.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Run {
    pub pid: u32,
    /// The folder it ran in, with symlinks resolved.
    pub cwd: PathBuf,
    /// Its arguments, without the program.
    pub args: Vec<String>,
}

impl StandIn {
    /// The stand-in that belongs in `dir`; nothing is written until [`StandIn::install`].
    pub fn in_dir(dir: &Path) -> Self {
        StandIn {
            program: dir.join("bin $HOME;x 'q'").join("claude"),
            runs: dir.join("stand-in-runs"),
        }
    }

    /// Writes the program and its runs folder; returns the program's path.
    pub fn install(&self) -> PathBuf {
        use std::os::unix::fs::PermissionsExt;
        fs::create_dir_all(&self.runs).unwrap();
        let script = format!(
            "#!/bin/sh\nout='{runs}'/$$\n\
             {{ echo \"$$\"; pwd -P; for a in \"$@\"; do echo \"arg:$a\"; done; }} > \"$out.tmp\"\n\
             mv \"$out.tmp\" \"$out\"\necho \"stand-in $*\"\nexec /bin/cat\n",
            runs = self.runs.display()
        );
        fs::create_dir_all(self.program.parent().unwrap()).unwrap();
        fs::write(&self.program, script).unwrap();
        fs::set_permissions(&self.program, fs::Permissions::from_mode(0o755)).unwrap();
        self.program.clone()
    }

    pub fn program(&self) -> &Path {
        &self.program
    }

    /// The finished runs so far, by pid; none before the first run.
    pub fn runs(&self) -> Vec<Run> {
        let Ok(dir) = fs::read_dir(&self.runs) else {
            return Vec::new();
        };
        let mut runs: Vec<Run> = dir
            .flatten()
            .map(|item| item.path())
            .filter(|path| path.extension().is_none())
            .map(|path| parse_run(&fs::read_to_string(path).unwrap()))
            .collect();
        runs.sort_by_key(|run| run.pid);
        runs
    }

    /// The pids of the finished runs so far.
    pub fn pids(&self) -> Vec<u32> {
        self.runs().into_iter().map(|run| run.pid).collect()
    }
}

fn parse_run(text: &str) -> Run {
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

/// Waits up to 5 s until none of `pids` runs any more; true when all are gone.
pub fn all_gone(pids: &[u32]) -> bool {
    let gone = || {
        pids.iter()
            .all(|&pid| SystemProcesses.start_time(pid) == ProcessStart::Missing)
    };
    let deadline = Instant::now() + GONE_WAIT;
    while !gone() && Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(10));
    }
    gone()
}
