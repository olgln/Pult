//! `Launcher::open_target` on a private tmux server: owned numbers are only attached to,
//! conversations go through `Launcher::open`.

use super::super::opened::{attach, unknown};
use super::env::{Env, ID_A, ID_B, is_unknown, running, started};
use crate::launch::{AttachTarget, Launcher, Opened, TargetError};
use crate::testing::session_name as name;
use crate::tmux::Tmux;

/// Shares its first eight characters with [`ID_A`].
const ID_A2: &str = "aaaaaaaa-0000-4000-8000-000000000003";

fn open(env: &mut Env, word: &str) -> Opened {
    let target = AttachTarget::parse(word).unwrap();
    env.launcher
        .open_target(&target, &mut env.snap, &running(&[]))
}

#[test]
fn an_owned_number_attaches_to_that_session_without_starting() {
    let mut env = Env::new();
    env.history(ID_A, &env.project());
    assert_eq!(env.open(ID_A, &running(&[])), started("pult-1"));
    env.runs(1);
    assert_eq!(open(&mut env, "1"), attach(name("pult-1"), false));
    assert_eq!(env.sessions(), ["pult-1"]);
    assert_eq!(env.stand_in.runs().len(), 1);
    env.finish();
}

#[test]
fn an_owned_number_needs_a_session_pult_owns() {
    let mut env = Env::new();
    env.server
        .query(&["new-session", "-d", "-s", "pult-5", "/bin/sleep", "600"]);
    assert_eq!(
        open(&mut env, "5"),
        unknown("The tmux session pult-5 was not started by Pult.")
    );
    assert_eq!(
        open(&mut env, "9"),
        unknown("There is no Pult session pult-9.")
    );
    assert_eq!(env.sessions(), ["pult-5"]);
    env.finish();
}

#[test]
fn an_owned_number_on_a_broken_tmux_is_unknown() {
    let mut env = Env::new();
    let broken = Launcher::new(Tmux::new("/nonexistent/tmux"));
    let target = AttachTarget::Owned(name("pult-1"));
    let opened = broken.open_target(&target, &mut env.snap, &running(&[]));
    let Opened::Unknown { message } = &opened else {
        panic!("{opened:?}");
    };
    assert!(
        message.starts_with("Cannot list the tmux sessions: "),
        "{message}"
    );
    env.finish();
}

#[test]
fn an_id_prefix_opens_the_conversation_once() {
    let mut env = Env::new();
    env.history(ID_A, &env.project());
    env.history(ID_B, &env.project());
    assert_eq!(open(&mut env, "aaaa"), started("pult-1"));
    let runs = env.runs(1);
    assert_eq!(runs[0].args, ["--resume", ID_A]);
    // Again by the full id: the startup-window guard attaches instead of a second copy.
    assert_eq!(open(&mut env, ID_A), attach(name("pult-1"), false));
    assert_eq!(env.sessions(), ["pult-1"]);
    assert_eq!(env.stand_in.runs().len(), 1);
    env.finish();
}

#[test]
fn an_unknown_or_ambiguous_prefix_starts_nothing() {
    let mut env = Env::new();
    env.history(ID_A, &env.project());
    env.history(ID_A2, &env.project());
    assert_eq!(
        open(&mut env, "aaaa"),
        unknown(TargetError::Ambiguous(2).to_string())
    );
    let opened = open(&mut env, "cccc");
    assert_eq!(opened, unknown(TargetError::NotFound.to_string()));
    assert!(is_unknown(&opened));
    assert!(env.sessions().is_empty());
    assert!(env.stand_in.runs().is_empty());
    env.finish();
}
