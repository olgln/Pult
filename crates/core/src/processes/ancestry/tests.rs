use super::*;
use crate::processes::{ProcessStart, SystemProcesses};
use crate::testing::FakeProcesses;

/// A table that keeps the trait's default `parent`.
struct NoParents;

impl ProcessTable for NoParents {
    fn start_time(&self, _pid: u32) -> ProcessStart {
        ProcessStart::Missing
    }
}

#[test]
fn follows_parents_up_to_launchd() {
    let procs = FakeProcesses::default()
        .with_parent(500, 400)
        .with_parent(400, 300)
        .with_parent(300, 1);
    assert_eq!(ancestors(&procs, 500), [500, 400, 300]);
    let to_kernel = FakeProcesses::default().with_parent(500, 0);
    assert_eq!(ancestors(&to_kernel, 500), [500]);
}

#[test]
fn stops_at_an_unknown_parent() {
    let procs = FakeProcesses::default().with_parent(500, 400);
    assert_eq!(ancestors(&procs, 500), [500, 400]);
    assert_eq!(ancestors(&FakeProcesses::default(), 500), [500]);
    assert_eq!(ancestors(&NoParents, 500), [500]);
    assert_eq!(NoParents.start_time(500), ProcessStart::Missing);
}

#[test]
fn the_start_pid_is_kept_even_when_it_is_low() {
    let procs = FakeProcesses::default().with_parent(1, 7).with_parent(0, 7);
    assert_eq!(ancestors(&procs, 1), [1]);
    assert_eq!(ancestors(&procs, 0), [0]);
}

#[test]
fn stops_on_a_repeat() {
    let procs = FakeProcesses::default()
        .with_parent(500, 400)
        .with_parent(400, 500);
    assert_eq!(ancestors(&procs, 500), [500, 400]);
    let own = FakeProcesses::default().with_parent(500, 500);
    assert_eq!(ancestors(&own, 500), [500]);
}

#[test]
fn stops_after_the_step_limit() {
    let procs = (2..100u32).fold(FakeProcesses::default(), |t, pid| {
        t.with_parent(pid + 1, pid)
    });
    let chain = ancestors(&procs, 99);
    assert_eq!(chain.len(), MAX_ANCESTOR_STEPS + 1);
    assert_eq!(chain[0], 99);
    assert_eq!(chain[MAX_ANCESTOR_STEPS], 99 - MAX_ANCESTOR_STEPS as u32);
}

#[test]
fn ps_output_parsing() {
    assert_eq!(parse_parent(Some(0), "  4242\n"), Some(4242));
    assert_eq!(parse_parent(Some(0), "1"), Some(1));
    assert_eq!(parse_parent(Some(0), ""), None);
    assert_eq!(parse_parent(Some(0), "  \n"), None);
    assert_eq!(parse_parent(Some(0), "-1"), None);
    assert_eq!(parse_parent(Some(0), "42 43"), None);
    assert_eq!(parse_parent(Some(0), "99999999999"), None);
    assert_eq!(parse_parent(Some(1), ""), None);
    assert_eq!(parse_parent(Some(1), "4242"), None);
    assert_eq!(parse_parent(None, "4242"), None);
}

#[cfg(target_os = "macos")]
#[test]
fn the_real_table_knows_this_process_parent() {
    let parent = SystemProcesses.parent(std::process::id());
    assert!(parent.is_some_and(|p| p > 0), "{parent:?}");
    assert_eq!(SystemProcesses.parent(u32::MAX), None);
    assert_eq!(SystemProcesses.parent(0), None);
}

#[test]
fn a_missing_ps_gives_no_parent() {
    assert_eq!(run_ps_parent("/nonexistent/pult-test/ps", 4242), None);
}
