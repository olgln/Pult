//! The startup-window guard: a second open right away attaches; a pane that moved on to
//! another conversation does not count.

use super::super::opened::attach;
use super::env::{Env, ID_A, ID_B, entry, running, started};
use crate::testing::session_name as name;

#[test]
fn a_second_open_right_away_attaches_to_the_same_session() {
    let mut env = Env::new();
    env.history(ID_A, &env.project());
    assert_eq!(env.open(ID_A, &running(&[])), started("pult-1"));
    // The registry has not seen the new process yet: the guard attaches.
    assert_eq!(env.open(ID_A, &running(&[])), attach(name("pult-1"), false));
    assert_eq!(env.sessions(), ["pult-1"]);

    // Once the registry reports it there, the row itself says attach.
    env.registry(&entry(7001, ID_A, "interactive", Some("pult-1:@1.%1")));
    let opened = env.open(ID_A, &running(&[7001]));
    assert_eq!(opened, attach(name("pult-1"), false));
    assert_eq!(env.sessions(), ["pult-1"]);
    assert_eq!(env.runs(1).len(), 1);
    env.finish();
}

#[test]
fn the_guard_ignores_a_session_whose_pane_moved_on() {
    let mut env = Env::new();
    env.history(ID_A, &env.project());
    assert_eq!(env.open(ID_A, &running(&[])), started("pult-1"));
    // The pane of pult-1 now runs another conversation.
    env.registry(&entry(7002, ID_B, "interactive", Some("pult-1:@1.%1")));
    assert_eq!(env.open(ID_A, &running(&[7002])), started("pult-2"));
    assert_eq!(env.sessions(), ["pult-1", "pult-2"]);
    assert_eq!(env.runs(2).len(), 2);
    env.finish();
}
