//! Claims, liveness, place and status: which process describes a row, and how sure Pult is.

use super::*;

#[test]
fn alive_in_an_owned_tmux_session_is_in_pult() {
    let row = one(
        in_tmux(entry(10, Some(ID_A)), "pult-1"),
        Liveness::Alive,
        &[tmux("pult-1", true)],
    );
    assert_eq!(row.status, Status::Idle);
    assert_eq!(row.liveness, SessionLiveness::Alive);
    assert_eq!(row.place, Some(Place::Pult));
    assert_eq!(row.tmux_session.as_deref(), Some("pult-1"));
    assert_eq!(row.pids, [10]);
    assert_eq!(row.kind, Some(ProcessKind::Interactive));
}

#[test]
fn busy_is_working_and_other_statuses_are_idle() {
    let mut busy = entry(10, Some(ID_A));
    busy.status = Some("busy".to_string());
    assert_eq!(one(busy, Liveness::Alive, &[]).status, Status::Working);
    for status in [None, Some("idle"), Some("thinking-hard")] {
        let mut e = entry(10, Some(ID_A));
        e.status = status.map(str::to_string);
        assert_eq!(one(e, Liveness::Alive, &[]).status, Status::Idle);
    }
}

#[test]
fn a_tmux_session_pult_did_not_start_is_external() {
    // Owned needs both the prefix and the option.
    for info in [
        tmux("work", false),
        tmux("pult-2", false),
        tmux("work", true),
    ] {
        let name = info.name.clone();
        let row = one(
            in_tmux(entry(10, Some(ID_A)), &name),
            Liveness::Alive,
            &[info],
        );
        assert_eq!(row.place, Some(Place::External), "{name}");
        assert_eq!(row.tmux_session, Some(name));
        assert_eq!(row.liveness, SessionLiveness::Alive);
    }
}

#[test]
fn outside_tmux_is_a_terminal_or_a_background_job() {
    let row = one(
        entry(10, Some(ID_A)),
        Liveness::Alive,
        &[tmux("pult-1", true)],
    );
    assert_eq!(row.place, Some(Place::Terminal));
    assert_eq!(row.tmux_session, None);
    assert_eq!(row.liveness, SessionLiveness::Alive);

    let mut job = entry(10, Some(ID_A));
    job.kind = Kind::Background;
    let row = one(job, Liveness::Alive, &[]);
    assert_eq!(row.place, Some(Place::Background));
    assert_eq!(row.kind, Some(ProcessKind::Background));

    let mut odd = entry(10, Some(ID_A));
    odd.kind = Kind::Unknown("daemon".to_string());
    let row = one(odd, Liveness::Alive, &[]);
    assert_eq!(row.place, Some(Place::Terminal));
    assert_eq!(row.kind, Some(ProcessKind::Other));
}

#[test]
fn a_tmux_session_missing_from_the_list_is_uncertain() {
    let mut e = in_tmux(entry(10, Some(ID_A)), "pult-9");
    e.name = Some("registry name".to_string());
    e.status = Some("busy".to_string());
    for list in [vec![], vec![tmux("pult-1", true)]] {
        let row = one(e.clone(), Liveness::Alive, &list);
        assert_eq!(row.liveness, SessionLiveness::Unknown);
        assert_eq!(row.status, Status::Working);
        assert_eq!(row.place, None);
        assert_eq!(row.tmux_session, None);
        assert_eq!(row.pids, [10]);
        // The name of a process Pult cannot place is not trusted.
        assert_eq!(row.title, "Fix the login flow");
    }
}

#[test]
fn unknown_liveness_is_uncertain_never_not_running() {
    let mut e = entry(10, Some(ID_A));
    e.name = Some("registry name".to_string());
    let row = one(e, Liveness::Unknown, &[]);
    assert_eq!(row.liveness, SessionLiveness::Unknown);
    assert_ne!(row.status, Status::NotRunning);
    assert_eq!(row.status, Status::Idle);
    assert_eq!(row.pids, [10]);
    assert_eq!(row.place, Some(Place::Terminal));
    assert_eq!(row.title, "Fix the login flow");
}

#[test]
fn dead_entries_are_ignored() {
    let mut e = entry(10, Some(ID_A));
    e.status = Some("busy".to_string());
    e.updated_at = Some(T0 + 60_000);
    let row = one(e, Liveness::Dead, &[]);
    assert_eq!(row.status, Status::NotRunning);
    assert_eq!(row.liveness, SessionLiveness::NotRunning);
    assert_eq!(row.since, T0);
    assert!(row.pids.is_empty());
    // A dead entry without history makes no row.
    assert!(run(&[], &[(entry(11, Some(ID_B)), Liveness::Dead)], &[]).is_empty());
}

#[test]
fn an_entry_without_a_session_id_makes_no_row() {
    let registry = [
        (entry(10, None), Liveness::Alive),
        (entry(11, None), Liveness::Unknown),
    ];
    assert!(run(&[], &registry, &[]).is_empty());
    let rows = run(&[history(ID_A)], &registry, &[]);
    assert_eq!(rows.len(), 1);
    assert!(rows[0].pids.is_empty());
}

#[test]
fn a_brand_new_session_comes_from_the_registry_alone() {
    let mut e = in_tmux(entry(10, Some(ID_B)), "pult-3");
    e.name = Some("  new\n session ".to_string());
    e.updated_at = Some(T0 + 1_000);
    e.cwd = Some("/home/dev/acme-web".to_string());
    let rows = run(&[], &[(e, Liveness::Alive)], &[tmux("pult-3", true)]);
    assert_eq!(rows.len(), 1);
    let row = &rows[0];
    assert_eq!(row.id, ID_B);
    assert_eq!(row.title, "new session");
    assert_eq!(row.project, "acme-web");
    assert_eq!(row.cwd.as_deref(), Some("/home/dev/acme-web"));
    assert_eq!(row.branch, None);
    assert_eq!(row.since, T0 + 1_000);
    assert_eq!(row.liveness, SessionLiveness::Alive);
    assert_eq!(row.place, Some(Place::Pult));

    // Nothing but an id: untitled, unknown project, no time.
    let mut bare = entry(11, Some(ID_C));
    bare.cwd = None;
    let rows = run(&[], &[(bare, Liveness::Unknown)], &[]);
    assert_eq!(rows[0].title, UNTITLED);
    assert_eq!(rows[0].project, UNKNOWN_PROJECT);
    assert_eq!(rows[0].since, 0);
    assert_eq!(rows[0].liveness, SessionLiveness::Unknown);
}

#[test]
fn two_alive_claims_keep_both_with_the_newest_first() {
    let mut old = in_tmux(entry(10, Some(ID_A)), "work");
    old.updated_at = Some(T0 + 1_000);
    let mut new = entry(20, Some(ID_A));
    new.updated_at = Some(T0 + 2_000);
    new.status = Some("busy".to_string());
    let registry = [(old, Liveness::Alive), (new, Liveness::Alive)];
    let rows = run(&[history(ID_A)], &registry, &[tmux("work", false)]);
    assert_eq!(rows.len(), 1);
    let row = &rows[0];
    assert!(row.conflict);
    assert_eq!(row.pids, [20, 10]);
    assert_eq!(row.status, Status::Working);
    assert_eq!(row.place, Some(Place::Terminal));
    assert_eq!(row.since, T0 + 2_000);
}

#[test]
fn an_alive_claim_describes_the_row_before_a_newer_unknown_one() {
    let mut alive = entry(10, Some(ID_A));
    alive.updated_at = Some(T0 + 1_000);
    let mut unsure = entry(20, Some(ID_A));
    unsure.updated_at = Some(T0 + 9_000);
    unsure.status = Some("busy".to_string());
    let registry = [(unsure, Liveness::Unknown), (alive, Liveness::Alive)];
    let row = &run(&[history(ID_A)], &registry, &[])[0];
    assert!(row.conflict);
    assert_eq!(row.pids, [10, 20]);
    assert_eq!(row.liveness, SessionLiveness::Alive);
    assert_eq!(row.status, Status::Idle);
    assert_eq!(row.since, T0 + 9_000);
}

#[test]
fn equal_claims_are_ordered_by_pid() {
    let registry = [
        (entry(30, Some(ID_A)), Liveness::Alive),
        (entry(20, Some(ID_A)), Liveness::Alive),
    ];
    assert_eq!(run(&[], &registry, &[])[0].pids, [20, 30]);
}
