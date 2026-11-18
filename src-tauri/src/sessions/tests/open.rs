//! The log wording of open results. Opening itself runs through the commands' IPC tests
//! (`commands/tests/sessions.rs`), with a private tmux server and a stand-in `claude`.

use pult_core::launch::Opened;
use pult_core::testing::session_name;

use super::super::open::describe;

#[test]
fn results_are_described_for_the_log() {
    let attach = Opened::Attach {
        tmux_session: session_name("pult-2"),
        started: true,
    };
    assert_eq!(describe(&attach), "attach to pult-2 (started: true)");
    let message = "m".to_string();
    assert_eq!(
        describe(&Opened::Elsewhere {
            message: message.clone()
        }),
        "elsewhere: m"
    );
    assert_eq!(describe(&Opened::Unknown { message }), "unknown: m");
}
