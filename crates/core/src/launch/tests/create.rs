//! Creating the owned session: the folder check, the command that no shell parses, and the
//! next free name when one is taken in a race.

use std::fs;
use std::path::PathBuf;

use super::env::{Env, ID_A, is_unknown, started};
use crate::launch::Launcher;
use crate::testing::session_name as name;
use crate::tmux::{SessionInfo, Tmux};

#[test]
fn a_name_taken_in_a_race_moves_on_to_the_next_name() {
    let env = Env::new();
    let tmux = env.server.tmux();
    let sleeper = ["/bin/sleep".to_string(), "600".to_string()];
    tmux.create_owned_session(&name("pult-1"), &env.project(), &sleeper, None)
        .unwrap();
    // The list was read before pult-1 appeared.
    let command = env
        .launcher
        .command(vec!["claude".into(), "-p".into()])
        .unwrap();
    let opened = env.launcher.create(&[], &env.project(), &command, None);
    assert_eq!(opened, started("pult-2"));
    assert_eq!(env.runs(1)[0].args, ["-p"]);

    tmux.create_owned_session(&name("pult-3"), &env.project(), &sleeper, None)
        .unwrap();
    let stale = [SessionInfo {
        name: "pult-1".into(),
        attached: 0,
        owned_option: true,
    }];
    // pult-2 and pult-3 are taken, pult-4 is the third try.
    let opened = env.launcher.create(&stale, &env.project(), &command, None);
    assert_eq!(opened, started("pult-4"));
    // Every try collides: nothing is started.
    let opened = env.launcher.create(&stale, &env.project(), &sleeper, None);
    assert!(is_unknown(&opened), "{opened:?}");
    assert_eq!(env.sessions(), ["pult-1", "pult-2", "pult-3", "pult-4"]);
    env.finish();
}

#[test]
fn a_new_session_runs_the_program_with_the_extra_flags() {
    let env = Env::new();
    let extra = ["--model".to_string(), "opus".to_string()];
    assert_eq!(
        env.launcher.new_session(&env.project(), &extra),
        started("pult-1")
    );
    let runs = env.runs(1);
    assert_eq!(runs[0].args, extra);
    assert_eq!(runs[0].cwd, env.project().canonicalize().unwrap());
    assert_eq!(env.option("pult-1", "@pult_owned"), "1");
    assert_eq!(env.option("pult-1", "@pult_resume"), "");
    env.finish();
}

#[test]
fn a_new_session_without_flags_runs_the_bare_program_safely() {
    let env = Env::new();
    // The stand-in's folder name holds `$`, `;`, quotes and a space.
    assert_eq!(
        env.launcher.new_session(&env.project(), &[]),
        started("pult-1")
    );
    assert!(env.runs(1)[0].args.is_empty());
    assert_eq!(env.sessions(), ["pult-1"]);
    env.finish();
}

#[test]
fn a_new_session_needs_an_existing_folder() {
    let env = Env::new();
    let file = env.home.path().join("a-file");
    fs::write(&file, "").unwrap();
    for cwd in [env.home.path().join("gone"), file, PathBuf::from("project")] {
        let opened = env.launcher.new_session(&cwd, &[]);
        assert!(is_unknown(&opened), "{cwd:?}: {opened:?}");
    }
    assert!(env.sessions().is_empty());
    env.finish();
}

#[test]
fn a_lone_program_is_never_parsed_by_a_shell() {
    let launcher = Launcher::new(Tmux::new("tmux"));
    assert_eq!(
        launcher.command(vec!["claude".into()]).unwrap(),
        ["/bin/sh", "-c", "exec \"$0\"", "claude"]
    );
    assert_eq!(
        launcher
            .command(vec!["claude".into(), "--resume".into(), ID_A.into()])
            .unwrap(),
        ["claude", "--resume", ID_A]
    );
    let odd = launcher.with_program("/opt/a b;$x/claude").unwrap();
    assert_eq!(
        odd.command(vec!["claude".into()]).unwrap(),
        ["/bin/sh", "-c", "exec \"$0\"", "/opt/a b;$x/claude"]
    );
}
