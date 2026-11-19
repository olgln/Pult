//! Listing sessions, ownership and the next owned name.

use super::*;
use crate::tmux::list::{is_no_server, parse_sessions};

#[test]
fn parses_list_sessions_output() {
    let out = "pult-1\t1\t1\nclaude\t0\t\npult-2\t0\t\nbroken line\nx\tnot-a-number\t1\n\
               \t0\t1\ntoo\t1\t1\textra\n";
    assert_eq!(
        parse_sessions(out),
        [
            SessionInfo {
                name: "pult-1".into(),
                attached: 1,
                owned_option: true
            },
            SessionInfo {
                name: "claude".into(),
                attached: 0,
                owned_option: false
            },
            SessionInfo {
                name: "pult-2".into(),
                attached: 0,
                owned_option: false
            },
        ]
    );
    assert!(parse_sessions("").is_empty());
}

fn info(name: &str, owned_option: bool) -> SessionInfo {
    SessionInfo {
        name: name.into(),
        attached: 0,
        owned_option,
    }
}

#[test]
fn ownership_needs_the_prefix_and_the_option() {
    assert!(info("pult-1", true).is_owned());
    assert!(!info("pult-1", false).is_owned());
    assert!(!info("claude", true).is_owned());
    assert!(!info("claude", false).is_owned());
}

#[test]
fn next_owned_name_counts_up_from_the_highest() {
    assert_eq!(next_owned_name(&[]).as_str(), "pult-1");
    let existing = [
        info("pult-2", true),
        info("pult-dev", true),
        info("claude", false),
        info("pult-10", false),
        info("pult-x3", true),
    ];
    assert_eq!(next_owned_name(&existing).as_str(), "pult-11");
}

#[test]
fn recognises_no_server_messages() {
    assert!(is_no_server("no server running on /tmp/tmux-0/x\n"));
    assert!(is_no_server(
        "error connecting to /tmp/tmux-0/x (No such file or directory)\n"
    ));
    assert!(!is_no_server("can't find session: x\n"));
}
