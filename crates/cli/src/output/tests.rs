//! Tests for the parts of a `pult list` row.

use super::*;

#[test]
fn line_parts() {
    assert_eq!(cut("short", 60), "short");
    assert_eq!(cut("abcdef", 4), "abc…");
    assert_eq!(cut(&"é".repeat(61), 60).chars().count(), 60);
    assert_eq!(iso_time(0), "-");
    assert_eq!(iso_time(1_700_000_000_999), "2023-11-14T22:13:20Z");
    let names: Vec<&str> = Status::ALL.into_iter().map(status_name).collect();
    assert_eq!(
        names,
        [
            "working",
            "needs_you",
            "done",
            "idle",
            "error",
            "not_running"
        ]
    );
    for status in Status::ALL {
        let json = serde_json::to_value(status).unwrap();
        assert_eq!(json.as_str(), Some(status_name(status)));
    }
    let places = [
        Place::Pult,
        Place::External,
        Place::Terminal,
        Place::Background,
    ];
    for place in places {
        let json = serde_json::to_value(place).unwrap();
        assert_eq!(json.as_str(), Some(place_tag(Some(place))));
    }
    assert_eq!(place_tag(None), "-");
}
