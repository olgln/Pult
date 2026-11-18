use super::*;
use crate::processes::registry::read_dir;
use crate::processes::registry::tests::entry;
use crate::testing::{FakeProcesses, fixture};

#[test]
fn lstart_parsing() {
    let parse = StartTime::parse_lstart;
    assert_eq!(
        parse("Tue Nov 14 22:13:20 2023"),
        Some(StartTime(1_700_000_000))
    );
    assert_eq!(parse("Thu Jan  1 00:00:00 1970\n"), Some(StartTime(0)));
    assert_eq!(
        parse("  Thu Feb 29 12:00:00 2024    "),
        Some(StartTime(1_709_208_000))
    );
    assert_eq!(
        parse("Sat Mar  1 00:00:00 2000"),
        Some(StartTime(951_868_800))
    );
    for bad in [
        "",
        "Tue Nov 14 22:13:20",
        "Tue Nov 14 22:13:20 2023 extra",
        "Tue Foo 14 22:13:20 2023",
        "Tue Nov 0 22:13:20 2023",
        "Tue Nov 32 22:13:20 2023",
        "Tue Nov xx 22:13:20 2023",
        "Tue Nov 14 22:13:20 1969",
        "Tue Nov 14 22:13:20 year",
        "Tue Nov 14 22:13 2023",
        "Tue Nov 14 22:13:20:01 2023",
        "Tue Nov 14 22:xx:20 2023",
        "Tue Nov 14 24:00:00 2023",
        "Tue Nov 14 23:60:00 2023",
        "Tue Nov 14 23:59:61 2023",
        "1700000000",
    ] {
        assert_eq!(parse(bad), None, "{bad:?}");
    }
}

#[test]
fn start_times_match_within_tolerance() {
    let t = StartTime(1_000);
    assert!(t.matches(StartTime(1_000)));
    assert!(t.matches(StartTime(1_001)));
    assert!(t.matches(StartTime(999)));
    assert!(!t.matches(StartTime(1_002)));
    assert!(!t.matches(StartTime(998)));
}

fn with_entry(proc_start: Option<&str>) -> RegistryEntry {
    let mut e = RegistryEntry::parse(4242, b"{}").unwrap();
    e.proc_start = proc_start.map(str::to_string);
    e
}

fn table(pid: u32, start: ProcessStart) -> FakeProcesses {
    FakeProcesses::new([(pid, start)])
}

#[test]
fn liveness() {
    const STARTED: &str = "Tue Nov 14 22:13:20 2023";
    let at = |secs| ProcessStart::At(StartTime(secs));
    let alive = with_entry(Some(STARTED));

    assert_eq!(
        is_alive(&alive, &table(4242, at(1_700_000_000))),
        Liveness::Alive
    );
    assert_eq!(
        is_alive(&alive, &table(4242, at(1_700_000_001))),
        Liveness::Alive
    );
    // The pid now belongs to a process started later: reused pid.
    assert_eq!(
        is_alive(&alive, &table(4242, at(1_700_086_400))),
        Liveness::Dead
    );
    // No such process.
    assert_eq!(is_alive(&alive, &table(1, at(0))), Liveness::Dead);
    // The process table could not be read.
    assert_eq!(
        is_alive(&alive, &table(4242, ProcessStart::Unknown)),
        Liveness::Unknown
    );
    // The pid exists but the entry has no usable procStart.
    let running = table(4242, at(1_700_000_000));
    assert_eq!(is_alive(&with_entry(None), &running), Liveness::Unknown);
    assert_eq!(
        is_alive(&with_entry(Some("soon")), &running),
        Liveness::Unknown
    );
    // No procStart and no process: nothing is running.
    assert_eq!(
        is_alive(&with_entry(None), &table(1, at(0))),
        Liveness::Dead
    );
}

#[test]
fn a_time_zone_shift_is_unknown_not_dead() {
    const STARTED: &str = "Tue Nov 14 22:13:20 2023";
    const AT: i64 = 1_700_000_000;
    let entry = with_entry(Some(STARTED));
    let check = |offset: i64| {
        is_alive(
            &entry,
            &table(4242, ProcessStart::At(StartTime(AT + offset))),
        )
    };
    let unknown = [
        900,                  // +15 min
        -3_600,               // -1 h
        -(5 * 3_600 + 1_800), // -5 h 30 min
        5 * 3_600 + 2_700,    // +5 h 45 min
        3_600 - 1,            // 1 h within tolerance
        3_600 + 1,
        14 * 3_600,        // the largest offset
        -(14 * 3_600) - 1, // the largest offset within tolerance
    ];
    for offset in unknown {
        assert_eq!(check(offset), Liveness::Unknown, "offset {offset}");
    }
    let dead = [
        7 * 60,  // not a multiple of 15 min
        900 + 2, // outside the tolerance
        900 - 2,
        14 * 3_600 + 900,  // beyond 14 h
        24 * 3_600,        // a day later
        -(14 * 3_600) - 2, // beyond 14 h and the tolerance
    ];
    for offset in dead {
        assert_eq!(check(offset), Liveness::Dead, "offset {offset}");
    }
    // Still alive within the tolerance, and still dead when the pid is gone.
    assert_eq!(check(1), Liveness::Alive);
    assert_eq!(
        is_alive(&entry, &table(1, ProcessStart::At(StartTime(AT + 3_600)))),
        Liveness::Dead
    );
}

#[test]
fn conflicting_pids_are_unknown() {
    let entries = read_dir(&fixture("registry"));
    let e = entry(&entries, 4247);
    let both = FakeProcesses::new([
        (4247, ProcessStart::At(StartTime(1_700_000_000))),
        (5000, ProcessStart::At(StartTime(1_700_000_000))),
    ]);
    assert_eq!(is_alive(e, &both), Liveness::Unknown);
    assert_eq!(is_alive(e, &FakeProcesses::default()), Liveness::Unknown);
}

#[test]
fn ps_output_is_interpreted() {
    assert_eq!(
        ps_result(Some(0), "Tue Nov 14 22:13:20 2023    \n"),
        ProcessStart::At(StartTime(1_700_000_000))
    );
    assert_eq!(ps_result(Some(0), "garbage\n"), ProcessStart::Unknown);
    assert_eq!(ps_result(Some(1), ""), ProcessStart::Missing);
    assert_eq!(ps_result(Some(1), "something\n"), ProcessStart::Unknown);
    assert_eq!(ps_result(Some(2), ""), ProcessStart::Unknown);
    assert_eq!(ps_result(None, ""), ProcessStart::Unknown);
}

#[cfg(target_os = "macos")]
#[test]
fn system_processes_sees_this_process() {
    let probe = SystemProcesses.start_time(std::process::id());
    let started = match probe {
        ProcessStart::At(t) => t.0,
        _ => i64::MIN,
    };
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_secs() as i64;
    // Started within the last day, and not in the future: the UTC reading is right.
    assert!(
        started <= now + 1 && started > now - 86_400,
        "probe {probe:?} vs now {now}"
    );
}

#[cfg(target_os = "macos")]
#[test]
fn system_processes_reports_missing_pids() {
    // macOS pids stay below 100000, so these never exist.
    assert_eq!(SystemProcesses.start_time(u32::MAX), ProcessStart::Missing);
    assert_eq!(SystemProcesses.start_time(0), ProcessStart::Missing);
}

#[test]
fn a_missing_ps_is_unknown() {
    assert_eq!(
        run_ps("/nonexistent/pult-test/ps", 4242),
        ProcessStart::Unknown
    );
}
