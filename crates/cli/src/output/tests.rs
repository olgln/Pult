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

#[test]
fn age_is_short_and_never_negative() {
    let now = 10 * 86_400_000;
    let ago = |ms: u64| age(now - ms, now);
    assert_eq!(age(0, now), "-");
    assert_eq!(age(now + 5_000, now), "now");
    assert_eq!(ago(59_999), "now");
    assert_eq!(ago(60_000), "1m");
    assert_eq!(ago(59 * 60_000), "59m");
    assert_eq!(ago(3_600_000), "1h");
    assert_eq!(ago(86_399_999), "23h");
    assert_eq!(ago(86_400_000), "1d");
    assert_eq!(ago(9 * 86_400_000), "9d");
}
