//! The model serializes the way the UI expects, and `Status::ALL` stays complete.

use super::*;

const ALL: [(Status, &str); 6] = [
    (Status::Working, "working"),
    (Status::NeedsYou, "needs_you"),
    (Status::Done, "done"),
    (Status::Idle, "idle"),
    (Status::Error, "error"),
    (Status::NotRunning, "not_running"),
];

#[test]
fn serializes_to_snake_case_strings() {
    for (status, name) in ALL {
        let json = serde_json::to_string(&status).unwrap();
        assert_eq!(json, format!("\"{name}\""));
    }
}

#[test]
fn round_trips_through_json() {
    for (status, _) in ALL {
        let json = serde_json::to_string(&status).unwrap();
        let back: Status = serde_json::from_str(&json).unwrap();
        assert_eq!(back, status);
    }
}

/// Fails to compile when a variant is added, so `Status::ALL` cannot fall behind.
fn position(status: Status) -> usize {
    match status {
        Status::Working => 0,
        Status::NeedsYou => 1,
        Status::Done => 2,
        Status::Idle => 3,
        Status::Error => 4,
        Status::NotRunning => 5,
    }
}

#[test]
fn all_lists_every_variant_in_order() {
    for (index, status) in Status::ALL.into_iter().enumerate() {
        assert_eq!(position(status), index, "{status:?}");
    }
    assert_eq!(Status::ALL, ALL.map(|(s, _)| s));
}

#[test]
fn matches_the_list_shared_with_the_ui() {
    let shared: Vec<String> =
        serde_json::from_str(include_str!("../../../tests/fixtures/statuses.json")).unwrap();
    let ours: Vec<String> = Status::ALL
        .iter()
        .map(|s| {
            serde_json::to_value(s)
                .unwrap()
                .as_str()
                .unwrap()
                .to_string()
        })
        .collect();
    assert_eq!(ours, shared);
}

#[test]
fn rejects_unknown_values() {
    assert!(serde_json::from_str::<Status>("\"elsewhere\"").is_err());
    assert!(serde_json::from_str::<Status>("\"Working\"").is_err());
}

#[test]
fn enum_values_match_the_ui() {
    let names = |values: Vec<serde_json::Value>| -> Vec<String> {
        values
            .iter()
            .map(|v| v.as_str().unwrap().to_string())
            .collect()
    };
    let places = [
        Place::Pult,
        Place::External,
        Place::Terminal,
        Place::Background,
    ];
    let places = places.map(|p| serde_json::to_value(p).unwrap()).to_vec();
    assert_eq!(
        names(places),
        ["pult", "external", "terminal", "background"]
    );
    let liveness = [
        SessionLiveness::Alive,
        SessionLiveness::Unknown,
        SessionLiveness::NotRunning,
    ];
    let liveness = liveness.map(|l| serde_json::to_value(l).unwrap()).to_vec();
    assert_eq!(names(liveness), ["alive", "unknown", "not_running"]);
    let kinds = [
        ProcessKind::Interactive,
        ProcessKind::Background,
        ProcessKind::Other,
    ];
    let kinds = kinds.map(|k| serde_json::to_value(k).unwrap()).to_vec();
    assert_eq!(names(kinds), ["interactive", "background", "other"]);
    let doing = Doing {
        tool: "Bash".to_string(),
        detail: "cargo test".to_string(),
    };
    let json = serde_json::to_value(&doing).unwrap();
    assert_eq!(
        json,
        serde_json::json!({"tool": "Bash", "detail": "cargo test"})
    );
}

#[test]
fn as_str_is_the_serialized_name() {
    for (status, name) in ALL {
        assert_eq!(status.as_str(), name);
        assert_eq!(serde_json::to_value(status).unwrap(), name);
    }
    for place in [
        Place::Pult,
        Place::External,
        Place::Terminal,
        Place::Background,
    ] {
        assert_eq!(serde_json::to_value(place).unwrap(), place.as_str());
    }
    assert_eq!(Place::Background.as_str(), "background");
}
