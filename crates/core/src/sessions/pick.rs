//! The order the CLI's picker shows sessions in (PLAN §5.5). The picker draws "New session
//! here" first, then [`PickOrder::here`], then [`PickOrder::others`].
//!
//! - Archived rows are in neither list: the picker never shows them.
//! - `here`: rows whose folder is the current folder, compared as paths (a trailing slash or
//!   a doubled separator does not matter; the filesystem is not read, so symlinks are not
//!   resolved). `others`: every other row, including rows with no known folder.
//! - Inside each list, rows that may be running (liveness other than `NotRunning`) come
//!   first, by status urgency (needs you, error, done, working, idle, then anything else),
//!   then by title ignoring case, then by id. Rows that are not running follow, the most
//!   recently active (`since`) first, then by id.
//! - Final tie-breaks (the exact title, then the input position) make the order total and
//!   deterministic even for duplicate ids.

use std::cmp::Ordering;
use std::path::Path;

use super::model::{Session, SessionLiveness, Status};

/// The rows of the picker, split by folder and ordered (see the module doc).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PickOrder<'a> {
    /// Sessions in the current folder, archived ones left out.
    pub here: Vec<&'a Session>,
    /// Every other session that is not archived.
    pub others: Vec<&'a Session>,
}

/// Splits the rows that are not archived into the sessions of `cwd` and the rest, each in
/// picker order.
pub fn pick_order<'a>(rows: &'a [Session], cwd: &Path) -> PickOrder<'a> {
    let (mut here, mut others): (Vec<&Session>, Vec<&Session>) = rows
        .iter()
        .filter(|row| !row.archived)
        .partition(|row| row.cwd.as_deref().is_some_and(|dir| Path::new(dir) == cwd));
    here.sort_by(|a, b| compare(a, b));
    others.sort_by(|a, b| compare(a, b));
    PickOrder { here, others }
}

fn compare(a: &Session, b: &Session) -> Ordering {
    let (stopped_a, stopped_b) = (is_stopped(a), is_stopped(b));
    if stopped_a != stopped_b {
        return stopped_a.cmp(&stopped_b);
    }
    let first = if stopped_a {
        b.since.cmp(&a.since)
    } else {
        urgency(a.status)
            .cmp(&urgency(b.status))
            .then_with(|| a.title.to_lowercase().cmp(&b.title.to_lowercase()))
    };
    first
        .then_with(|| a.id.cmp(&b.id))
        .then_with(|| a.title.cmp(&b.title))
}

fn is_stopped(row: &Session) -> bool {
    row.liveness == SessionLiveness::NotRunning
}

/// Lower is more urgent.
fn urgency(status: Status) -> u8 {
    match status {
        Status::NeedsYou => 0,
        Status::Error => 1,
        Status::Done => 2,
        Status::Working => 3,
        Status::Idle => 4,
        Status::NotRunning => 5,
    }
}

#[cfg(test)]
mod tests;
