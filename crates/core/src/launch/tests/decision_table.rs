//! Every combination of the fields the decision reads. `Start` and `Attach` appear only for
//! the exact combinations the safety rule allows.

use super::*;

#[test]
fn start_and_attach_appear_only_where_allowed() {
    let livenesses = [
        SessionLiveness::Alive,
        SessionLiveness::Unknown,
        SessionLiveness::NotRunning,
    ];
    let places = [
        None,
        Some(Place::Pult),
        Some(Place::External),
        Some(Place::Terminal),
        Some(Place::Background),
    ];
    let kinds = [
        None,
        Some(ProcessKind::Interactive),
        Some(ProcessKind::Background),
        Some(ProcessKind::Other),
    ];
    let pid_lists: [Vec<u32>; 2] = [vec![], vec![4242]];
    let cwds = [None, Some(CWD.to_string())];
    let tmux_names = [
        None,
        Some("pult-1".to_string()),
        Some("bad name".to_string()),
    ];
    let ids = [ID, "--resume"];
    let mut count = 0;
    for liveness in livenesses {
        for place in places {
            for kind in kinds {
                for conflict in [false, true] {
                    for status in Status::ALL {
                        for pids in &pid_lists {
                            for cwd in &cwds {
                                for tmux in &tmux_names {
                                    for id in ids {
                                        let session = Session {
                                            id: id.to_string(),
                                            liveness,
                                            place,
                                            kind,
                                            conflict,
                                            status,
                                            pids: pids.clone(),
                                            cwd: cwd.clone(),
                                            tmux_session: tmux.clone(),
                                            ..not_running()
                                        };
                                        check_invariant(&session);
                                        count += 1;
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
    assert_eq!(count, 3 * 5 * 4 * 2 * 6 * 2 * 2 * 3 * 2);
}

fn check_invariant(s: &Session) {
    let action = open_action(s);
    let may_start = s.liveness == SessionLiveness::NotRunning
        && s.pids.is_empty()
        && !s.conflict
        && s.status == Status::NotRunning
        && s.place.is_none()
        && s.kind.is_none()
        && s.tmux_session.is_none()
        && s.cwd.is_some()
        && is_valid_id(&s.id);
    let may_attach = s.liveness == SessionLiveness::Alive
        && !s.conflict
        && !s.pids.is_empty()
        && s.status != Status::NotRunning
        && matches!(s.place, Some(Place::Pult | Place::External))
        && s.tmux_session.as_deref() == Some("pult-1");
    match &action {
        OpenAction::Start { session_id, cwd } => {
            assert!(may_start, "{s:?}");
            assert_eq!(session_id, &s.id);
            assert_eq!(cwd.to_str(), s.cwd.as_deref());
        }
        OpenAction::Attach { tmux_session } => {
            assert!(may_attach, "{s:?}");
            assert_eq!(Some(tmux_session.as_str()), s.tmux_session.as_deref());
        }
        OpenAction::Elsewhere { .. } => {
            assert_eq!(s.liveness, SessionLiveness::Alive, "{s:?}");
            assert!(!s.conflict, "{s:?}");
        }
        OpenAction::Unknown { .. } => {}
    }
    assert_eq!(
        matches!(action, OpenAction::Start { .. }),
        may_start,
        "{s:?}"
    );
    assert_eq!(
        matches!(action, OpenAction::Attach { .. }),
        may_attach,
        "{s:?}"
    );
}
