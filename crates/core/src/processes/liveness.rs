//! Says whether the process behind a registry entry is really still alive.
//!
//! A pid can be reused by an unrelated process after Claude Code exits and leaves its file
//! behind, so "alive" needs the pid to exist *and* its start time to match the `procStart`
//! the file recorded. `procStart` is the text `ps -o lstart` prints with `TZ=UTC` and the C
//! locale, e.g. `Tue Nov 14 22:13:20 2023` (one-second resolution); [`SystemProcesses`] asks
//! `/bin/ps` the same question the same way.

use std::process::{Command, Stdio};

use super::registry::RegistryEntry;
use crate::time;

/// Start times this many seconds apart or closer count as the same process start.
pub const START_TOLERANCE_SECS: i64 = 1;

/// Time zone offsets are whole multiples of this.
const ZONE_STEP_SECS: i64 = 15 * 60;

/// The largest time zone offset handled (UTC+14).
const ZONE_MAX_SECS: i64 = 14 * 3_600;

/// A process start time in whole seconds since the Unix epoch.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StartTime(pub i64);

impl StartTime {
    /// Parses `ps -o lstart` output in the C locale and UTC, e.g. `Thu Nov  2 07:05:09 2023`.
    /// Extra whitespace is allowed; anything else gives `None`.
    pub fn parse_lstart(raw: &str) -> Option<StartTime> {
        time::lstart_secs(raw).map(StartTime)
    }

    /// Whether two readings describe the same process start.
    pub fn matches(self, other: StartTime) -> bool {
        (self.0 - other.0).abs() <= START_TOLERANCE_SECS
    }
}

/// What the process table says about one pid.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProcessStart {
    /// No process has this pid.
    Missing,
    /// A process with this pid started at this time.
    At(StartTime),
    /// The question could not be answered (the tool failed or printed something unexpected).
    Unknown,
}

/// Looks up processes by pid.
pub trait ProcessTable {
    fn start_time(&self, pid: u32) -> ProcessStart;

    /// The pid's parent, `None` when unknown. Tables that cannot tell keep this default.
    fn parent(&self, _pid: u32) -> Option<u32> {
        None
    }
}

/// The real process table, read with `/bin/ps -o lstart= -p <pid>` under `LC_ALL=C` and
/// `TZ=UTC`, the same text Claude Code stores in `procStart`; parents with
/// `/bin/ps -o ppid= -p <pid>` (see `ancestry`).
#[derive(Debug, Clone, Copy, Default)]
pub struct SystemProcesses;

impl ProcessTable for SystemProcesses {
    fn start_time(&self, pid: u32) -> ProcessStart {
        run_ps("/bin/ps", pid)
    }

    fn parent(&self, pid: u32) -> Option<u32> {
        super::ancestry::run_ps_parent("/bin/ps", pid)
    }
}

/// Runs `program` as `ps` for one pid.
fn run_ps(program: &str, pid: u32) -> ProcessStart {
    if pid == 0 {
        return ProcessStart::Missing;
    }
    let output = Command::new(program)
        .args(["-o", "lstart=", "-p", &pid.to_string()])
        .env("LC_ALL", "C")
        .env("TZ", "UTC")
        .stdin(Stdio::null())
        .output();
    match output {
        Ok(out) => ps_result(out.status.code(), &String::from_utf8_lossy(&out.stdout)),
        Err(_) => ProcessStart::Unknown,
    }
}

/// Interprets `ps`: exit 1 with no output means no such process.
fn ps_result(code: Option<i32>, stdout: &str) -> ProcessStart {
    match code {
        Some(0) => StartTime::parse_lstart(stdout).map_or(ProcessStart::Unknown, ProcessStart::At),
        Some(1) if stdout.trim().is_empty() => ProcessStart::Missing,
        _ => ProcessStart::Unknown,
    }
}

/// Whether the process behind an entry is still running.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Liveness {
    /// The pid exists and started when the entry says.
    Alive,
    /// No such pid, or the pid now belongs to a process that started at another time.
    Dead,
    /// Cannot tell: the pid exists but the entry has no usable `procStart`, the entry's
    /// pids disagree, the start times differ by what looks like a time zone shift, or the
    /// process table could not be read. Never treat as either.
    Unknown,
}

/// Checks one entry against the process table.
pub fn is_alive(entry: &RegistryEntry, procs: &impl ProcessTable) -> Liveness {
    if entry.conflicting_pid.is_some() {
        return Liveness::Unknown;
    }
    let actual = match procs.start_time(entry.pid) {
        ProcessStart::Missing => return Liveness::Dead,
        ProcessStart::Unknown => return Liveness::Unknown,
        ProcessStart::At(actual) => actual,
    };
    match entry
        .proc_start
        .as_deref()
        .and_then(StartTime::parse_lstart)
    {
        None => Liveness::Unknown,
        Some(expected) if expected.matches(actual) => Liveness::Alive,
        Some(expected) if looks_like_zone_shift(expected, actual) => Liveness::Unknown,
        Some(_) => Liveness::Dead,
    }
}

/// Whether two start times differ by a non-zero whole multiple of 15 minutes, up to 14 hours
/// (within [`START_TOLERANCE_SECS`]): the mark of a `procStart` written in another time zone
/// format, not of a reused pid.
fn looks_like_zone_shift(expected: StartTime, actual: StartTime) -> bool {
    let diff = (expected.0 - actual.0).abs();
    let off_step = diff % ZONE_STEP_SECS;
    let near_step =
        off_step <= START_TOLERANCE_SECS || ZONE_STEP_SECS - off_step <= START_TOLERANCE_SECS;
    diff > START_TOLERANCE_SECS && diff <= ZONE_MAX_SECS + START_TOLERANCE_SECS && near_step
}

#[cfg(test)]
mod tests;
