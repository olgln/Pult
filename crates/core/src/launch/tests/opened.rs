//! The answer to an open request, as JSON for the UI.

use super::super::opened::{cannot_list, unknown};
use super::env::started;
use crate::launch::Opened;
use crate::tmux::TmuxError;

#[test]
fn opened_serializes_as_tagged_json() {
    let json = |o: &Opened| serde_json::to_value(o).unwrap();
    assert_eq!(
        json(&started("pult-3")),
        serde_json::json!({"result": "attach", "tmuxSession": "pult-3", "started": true})
    );
    assert_eq!(
        json(&Opened::Elsewhere {
            message: "m".into()
        }),
        serde_json::json!({"result": "elsewhere", "message": "m"})
    );
    assert_eq!(
        json(&unknown("why")),
        serde_json::json!({"result": "unknown", "message": "why"})
    );
}

#[test]
fn a_tmux_that_cannot_list_is_unknown_with_the_error() {
    let err = TmuxError::Spawn("no such file".into());
    assert_eq!(
        cannot_list(&err),
        unknown("Cannot list the tmux sessions: could not run tmux: no such file")
    );
}
