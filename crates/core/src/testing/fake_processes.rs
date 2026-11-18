//! A process table with fixed answers, so liveness does not depend on what runs on the Mac.

use std::collections::HashMap;

use crate::processes::{ProcessStart, ProcessTable, StartTime};

/// A process table with fixed answers; pids not listed are missing. The default runs
/// nothing.
#[derive(Debug, Clone, Default)]
pub struct FakeProcesses(HashMap<u32, ProcessStart>);

impl FakeProcesses {
    pub fn new(table: impl IntoIterator<Item = (u32, ProcessStart)>) -> Self {
        FakeProcesses(table.into_iter().collect())
    }
}

impl ProcessTable for FakeProcesses {
    fn start_time(&self, pid: u32) -> ProcessStart {
        self.0.get(&pid).copied().unwrap_or(ProcessStart::Missing)
    }
}

/// A process started at `lstart` (`ps -o lstart` text, e.g. `Tue Nov 14 22:13:20 2023`).
/// Panics when the text does not parse.
pub fn started_at(lstart: &str) -> ProcessStart {
    ProcessStart::At(StartTime::parse_lstart(lstart).expect("a valid lstart time"))
}
