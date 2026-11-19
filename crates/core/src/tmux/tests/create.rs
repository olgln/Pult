//! Creating owned sessions, their resume tags and the attach and switch argvs.

use std::ffi::OsStr;
use std::path::Path;

use super::*;
use crate::tmux::create::parse_resume_tags;

#[test]
fn attach_argv_is_exact_and_utf8() {
    let t = Tmux::new("tmux").with_socket("s").unwrap();
    assert_eq!(
        t.attach_argv(&name("pult-dev")),
        ["tmux", "-L", "s", "-u", "attach-session", "-t", "=pult-dev"]
    );
}

#[test]
fn switch_argv_is_exact() {
    let t = Tmux::new("tmux").with_socket("s").unwrap();
    assert_eq!(
        t.switch_argv(&name("pult-3")),
        ["tmux", "-L", "s", "switch-client", "-t", "=pult-3"]
    );
    assert_eq!(
        Tmux::new("tmux").switch_argv(&name("pult-3")),
        ["tmux", "switch-client", "-t", "=pult-3"]
    );
}

#[test]
fn create_args_set_the_owned_options_in_the_same_call() {
    let args = Tmux::create_args(&name("pult-3"), Path::new("/work/acme"), &[], None).unwrap();
    assert_eq!(
        args,
        [
            "new-session",
            "-d",
            "-s",
            "pult-3",
            "-c",
            "/work/acme",
            ";",
            "set-option",
            "-t",
            "=pult-3:",
            "@pult_owned",
            "1",
            ";",
            "set-option",
            "-t",
            "=pult-3:",
            "status",
            "off",
            ";",
            "set-option",
            "-w",
            "-t",
            "=pult-3:",
            "window-size",
            "latest",
        ]
    );
}

#[test]
fn create_args_with_resume_tag_the_session_in_the_same_call() {
    let n = name("pult-4");
    let args = Tmux::create_args(&n, Path::new("/w"), &[], Some("abc-1")).unwrap();
    let plain = Tmux::create_args(&n, Path::new("/w"), &[], None).unwrap();
    let tag = [";", "set-option", "-t", "=pult-4:", "@pult_resume", "abc-1"];
    assert_eq!(&args[12..18], tag);
    let mut without = args.clone();
    without.drain(12..18);
    assert_eq!(without, plain);
}

#[test]
fn parses_resume_tags_of_owned_sessions_only() {
    let out = "pult-1\t1\tabc-1\npult-2\t1\t\nwork\t1\tabc-2\npult-3\t\tabc-3\n\
               pult-4\t1\tabc-4\textra\nbroken\npult-5\t1\tabc-5\n";
    let tag = |s: &str, id: &str| ResumeTag {
        session: name(s),
        session_id: id.to_string(),
    };
    assert_eq!(
        parse_resume_tags(out),
        [tag("pult-1", "abc-1"), tag("pult-5", "abc-5")]
    );
    assert!(parse_resume_tags("").is_empty());
}

#[test]
fn create_args_pass_the_command_as_separate_words() {
    let cmd = [
        "claude".to_string(),
        "--resume".to_string(),
        "a b;c".to_string(),
    ];
    let args = Tmux::create_args(&name("pult-1"), Path::new("/w"), &cmd, None).unwrap();
    assert_eq!(&args[6..9], ["claude", "--resume", "a b;c"]);
    assert_eq!(args[9], ";");
}

#[test]
fn create_args_reject_a_non_utf8_cwd() {
    use std::os::unix::ffi::OsStrExt;
    let cwd = Path::new(OsStr::from_bytes(b"/w/\xff"));
    assert_eq!(
        Tmux::create_args(&name("pult-1"), cwd, &[], None),
        Err(TmuxError::InvalidPath(cwd.to_path_buf()))
    );
}
