//! `pult pick` on a terminal driven by a stand-in `stty`: the picker between the alternate
//! screen sequences with the terminal restored before the attach, and the message when
//! standard input is not a terminal.

use std::process::ExitCode;

use super::World;
use crate::context::Context;
use crate::picker::render::HEADER;
use crate::picker::terminal::{ENTER, LEAVE};
use crate::test_support::{FakeStty, run_with};

#[test]
fn a_pick_on_the_terminal_restores_it_and_then_attaches() {
    let world = World::new();
    let stty = FakeStty::sized(20, 70);
    let ctx = Context {
        stty: Some(stty.program()),
        ..world.ctx()
    };
    let (code, out, err) = run_with(&ctx, &["pick"], &mut &b"\r"[..]);
    assert_eq!((code, err.as_str()), (ExitCode::SUCCESS, ""));
    assert!(out.starts_with(ENTER) && out.ends_with(LEAVE), "{out:?}");
    assert!(out.contains(HEADER));
    assert_eq!(stty.calls(), FakeStty::full_run());
    let calls = world.fake.calls();
    assert_eq!(calls.len(), 1);
    assert_eq!(
        calls[0].args[2..],
        ["-u", "attach-session", "-t", "=pult-1"]
    );
    world.finish();
}

#[test]
fn without_a_terminal_nothing_is_shown_or_started() {
    let world = World::new();
    let stty = FakeStty::not_a_terminal();
    let ctx = Context {
        stty: Some(stty.program()),
        ..world.ctx()
    };
    let (code, out, err) = run_with(&ctx, &["pick"], &mut &b"\r"[..]);
    assert_eq!((code, out.as_str()), (ExitCode::FAILURE, ""));
    assert_eq!(
        err,
        "pult: Cannot show the picker: not a terminal. Use 'pult list' and 'pult attach'.\n"
    );
    assert_eq!(stty.calls(), ["C|-g"]);
    assert!(world.fake.calls().is_empty());
    assert_eq!(world.sessions(), "keep");
    assert!(world.stand_in.runs().is_empty());
    world.finish();
}
