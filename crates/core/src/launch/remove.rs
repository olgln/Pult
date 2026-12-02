//! "Remove" on a stopped background session: Claude Code's own `claude rm <job-id>` takes it
//! off Claude Code's list of background sessions (its `jobs/<job-id>/` folder) and deletes
//! its worktree when that is safe; the conversation itself is kept.
//!
//! The decision is pure ([`removable_job`]): only a row with a job that no process claims
//! (liveness [`NotRunning`](SessionLiveness::NotRunning)) may be removed, never a live or
//! possibly live one. Running it ([`run_rm`]) is one argument vector, `rm <job-id>`, never a
//! shell string; no other option is ever passed (no `--force-remove-worktree`, no
//! `--discard-unpushed`).

use std::process::{Command, Stdio};

use super::launcher::Launcher;
use super::opened::CLAUDE_NOT_FOUND;
use crate::jobs::is_job_id;
use crate::log::log;
use crate::sessions::{Session, SessionLiveness};
use crate::text;

/// Shown for a row with no background job.
pub const NO_JOB: &str = "This session has no background job.";

/// Shown for a row that runs, or may run.
pub const NOT_STOPPED: &str = "Stop the session to remove it.";

/// Shown when the job's id could be read as an option or a path.
pub const NOT_A_JOB_ID: &str = "Its background job id is not a plain id.";

/// The answer when `claude rm` succeeds and prints nothing.
pub const REMOVED: &str = "Session removed";

/// The longest message passed on, in characters.
const MAX_MESSAGE_CHARS: usize = 200;

/// The job id `claude rm` may be given for `row`, or why it may not be removed.
pub fn removable_job(row: &Session) -> Result<&str, &'static str> {
    let job = row.job.as_ref().ok_or(NO_JOB)?;
    if row.liveness != SessionLiveness::NotRunning {
        return Err(NOT_STOPPED);
    }
    if !is_job_id(&job.id) {
        return Err(NOT_A_JOB_ID);
    }
    Ok(&job.id)
}

/// Runs `program rm <job_id>` and waits for it. `Ok` with its output on one line (or
/// [`REMOVED`] when it printed nothing) when it exits 0; `Err` with its output, or with the
/// exit code when it printed nothing, otherwise.
pub fn run_rm(program: &str, job_id: &str) -> Result<String, String> {
    if !is_job_id(job_id) {
        return Err(NOT_A_JOB_ID.to_string());
    }
    let output = Command::new(program)
        .args(["rm", job_id])
        .stdin(Stdio::null())
        .output()
        .map_err(|err| format!("Cannot run claude rm: {err}"))?;
    let printed = format!(
        "{}\n{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    let message =
        text::one_line(&printed).map(|line| text::cut_with_ellipsis(&line, MAX_MESSAGE_CHARS));
    if output.status.success() {
        Ok(message.unwrap_or_else(|| REMOVED.to_string()))
    } else {
        Err(message.unwrap_or_else(|| match output.status.code() {
            Some(code) => format!("claude rm failed with exit code {code}."),
            None => "claude rm was stopped by a signal.".to_string(),
        }))
    }
}

impl Launcher {
    /// "Remove" on `row`: runs `claude rm` on its job when [`removable_job`] allows it and a
    /// `claude` was found. The outcome is logged.
    pub fn remove(&self, row: &Session) -> Result<String, String> {
        let job_id = removable_job(row).map_err(str::to_string);
        let result = job_id.and_then(|job_id| {
            let program = self.program().ok_or(CLAUDE_NOT_FOUND.to_string())?;
            run_rm(program, job_id)
        });
        match &result {
            Ok(message) => log(format!("session {}: removed its job: {message}", row.id)),
            Err(message) => log(format!("session {}: not removed: {message}", row.id)),
        }
        result
    }
}
