//! A process's parent chain: which processes a pid descends from.
//!
//! The `pult hook` handler uses it to tell its own `claude` (the one that fired the hook,
//! possibly through a shell in between) from other `claude` processes. [`SystemProcesses`]
//! asks `/bin/ps -o ppid= -p <pid>`; the helpers for that live here so `liveness` stays
//! about start times.
//!
//! [`SystemProcesses`]: super::SystemProcesses

use std::process::{Command, Stdio};

use super::liveness::ProcessTable;

/// The most parents [`ancestors`] follows; real chains from a hook to `claude` are 1 to 3.
pub const MAX_ANCESTOR_STEPS: usize = 16;

/// `pid` followed by its parent, grandparent and so on. Stops before pid 0 or 1 (the kernel
/// and `launchd` are never anyone's `claude`), when a parent is unknown, when a pid repeats,
/// and after [`MAX_ANCESTOR_STEPS`] parents.
pub fn ancestors(procs: &impl ProcessTable, pid: u32) -> Vec<u32> {
    let mut chain = vec![pid];
    let mut current = pid;
    for _ in 0..MAX_ANCESTOR_STEPS {
        if current <= 1 {
            break;
        }
        match procs.parent(current) {
            Some(parent) if parent > 1 && !chain.contains(&parent) => {
                chain.push(parent);
                current = parent;
            }
            _ => break,
        }
    }
    chain
}

/// Runs `program` as `ps` to read one pid's parent; `None` when there is no such process
/// or the answer cannot be read.
pub(super) fn run_ps_parent(program: &str, pid: u32) -> Option<u32> {
    if pid == 0 {
        return None;
    }
    let output = Command::new(program)
        .args(["-o", "ppid=", "-p", &pid.to_string()])
        .env("LC_ALL", "C")
        .stdin(Stdio::null())
        .output()
        .ok()?;
    parse_parent(
        output.status.code(),
        &String::from_utf8_lossy(&output.stdout),
    )
}

/// Interprets `ps -o ppid=`: on success, one decimal pid with optional whitespace.
fn parse_parent(code: Option<i32>, stdout: &str) -> Option<u32> {
    if code != Some(0) {
        return None;
    }
    let text = stdout.trim();
    if text.is_empty() || !text.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    text.parse().ok()
}

#[cfg(test)]
mod tests;
