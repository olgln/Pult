//! The table of open terminals: distinct ids, routing, closing, a poisoned lock.

use super::super::Terminals;
use super::super::pty::{PtyError, Spawn, TermSize};
use crate::test_support::Recorder;

fn cat() -> Spawn {
    Spawn {
        argv: vec!["/bin/cat".into()],
        ..Spawn::default()
    }
}

fn size() -> TermSize {
    TermSize::new(80, 24).unwrap()
}

#[test]
fn ids_are_distinct_and_route_input() {
    let terminals = Terminals::default();
    let (a, b) = (Recorder::default(), Recorder::default());
    let ida = terminals.open(&cat(), size(), a.sink()).unwrap();
    let idb = terminals.open(&cat(), size(), b.sink()).unwrap();
    assert_ne!(ida, idb);
    assert_eq!(terminals.len(), 2);
    terminals.write(idb, b"to-b\n").unwrap();
    assert!(b.wait_for(|r| r.text().contains("to-b")));
    assert!(!a.text().contains("to-b"));
    terminals
        .resize(ida, TermSize::new(100, 30).unwrap())
        .unwrap();
    terminals.close(ida);
    assert!(a.exited());
    assert_eq!(terminals.len(), 1);
    assert_eq!(terminals.close_all(), 1);
    assert!(b.exited());
    assert_eq!(terminals.len(), 0);
}

#[test]
fn unknown_ids_are_closed() {
    let terminals = Terminals::default();
    assert_eq!(terminals.write(42, b"x"), Err(PtyError::Closed));
    assert_eq!(terminals.resize(42, size()), Err(PtyError::Closed));
    terminals.close(42);
    assert_eq!(terminals.close_all(), 0);
}

#[test]
fn a_failed_open_registers_nothing() {
    let terminals = Terminals::default();
    let rec = Recorder::default();
    assert_eq!(
        terminals.open(&Spawn::default(), size(), rec.sink()),
        Err(PtyError::EmptyCommand)
    );
    assert_eq!(terminals.len(), 0);
}

#[test]
fn a_poisoned_lock_still_works() {
    let terminals = std::sync::Arc::new(Terminals::default());
    let t = terminals.clone();
    let _ = std::thread::spawn(move || {
        let _guard = t.open.lock().unwrap();
        panic!("poison the lock");
    })
    .join();
    assert!(terminals.open.is_poisoned());
    assert_eq!(terminals.len(), 0);
}
