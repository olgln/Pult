//! A process table with fixed answers, so liveness and ancestry do not depend on what runs on
//! the Mac.

use std::collections::HashMap;

use crate::processes::{ProcessStart, ProcessTable, StartTime};

/// A process table with fixed answers; pids not listed are missing and have no known
/// parent. The default runs nothing.
#[derive(Debug, Clone, Default)]
pub struct FakeProcesses {
    starts: HashMap<u32, ProcessStart>,
    parents: HashMap<u32, u32>,
}

impl FakeProcesses {
    pub fn new(table: impl IntoIterator<Item = (u32, ProcessStart)>) -> Self {
        FakeProcesses {
            starts: table.into_iter().collect(),
            parents: HashMap::new(),
        }
    }

    /// The same table where `pid`'s parent is `parent`; a later call for `pid` replaces it.
    pub fn with_parent(mut self, pid: u32, parent: u32) -> Self {
        self.parents.insert(pid, parent);
        self
    }
}

impl ProcessTable for FakeProcesses {
    fn start_time(&self, pid: u32) -> ProcessStart {
        self.starts
            .get(&pid)
            .copied()
            .unwrap_or(ProcessStart::Missing)
    }

    fn parent(&self, pid: u32) -> Option<u32> {
        self.parents.get(&pid).copied()
    }
}

/// A process started at `lstart` (`ps -o lstart` text, e.g. `Tue Nov 14 22:13:20 2023`).
/// Panics when the text does not parse.
pub fn started_at(lstart: &str) -> ProcessStart {
    ProcessStart::At(StartTime::parse_lstart(lstart).expect("a valid lstart time"))
}
