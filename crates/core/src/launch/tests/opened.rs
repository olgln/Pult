//! The answer to an open request, as JSON for the UI.

use super::super::opened::unknown;
use super::env::started;
use crate::launch::Opened;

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
