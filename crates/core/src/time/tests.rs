use super::*;

#[test]
fn parses_rfc3339_timestamps() {
    assert_eq!(rfc3339("1970-01-01T00:00:00Z"), Some((0, 0)));
    assert_eq!(rfc3339("1970-01-01t00:00:01z"), Some((1, 0)));
    assert_eq!(rfc3339("1970-01-01 00:00:00.5Z"), Some((0, 500_000_000)));
    assert_eq!(
        rfc3339("1970-01-01T00:00:00.1234567891Z"),
        Some((0, 123_456_789))
    );
    assert_eq!(rfc3339("1970-01-01T03:00:00+03:00"), Some((0, 0)));
    assert_eq!(rfc3339("1969-12-31T19:30:00-04:30"), Some((0, 0)));
    assert_eq!(rfc3339("2000-03-01T00:00:00Z"), Some((951_868_800, 0)));
    assert_eq!(
        rfc3339("2026-03-14T09:21:40.512Z"),
        Some((1_773_480_100, 512_000_000))
    );
}

#[test]
fn rejects_malformed_timestamps() {
    for ts in [
        "",
        "2026-03-14",
        "2026/03/14T09:21:40Z",
        "2026-03/14T09:21:40Z",
        "2026-03-14X09:21:40Z",
        "2026-03-14T09-21:40Z",
        "2026-03-14T09:21-40Z",
        "2026-0a-14T09:21:40Z",
        "+026-03-14T09:21:40Z",
        "2026-13-14T09:21:40Z",
        "2026-00-14T09:21:40Z",
        "2026-03-00T09:21:40Z",
        "2026-03-32T09:21:40Z",
        "2026-03-14T24:21:40Z",
        "2026-03-14T09:60:40Z",
        "2026-03-14T09:21:40.Z",
        "2026-03-14T09:21:40",
        "2026-03-14T09:21:40ZZ",
        "2026-03-14T09:21:40+0300",
        "2026-03-14T09:21:40+03:0x",
        "2026-03-14T09:21:40 UTC",
        "2026-03-14T09:21:4ё",
    ] {
        assert_eq!(rfc3339(ts), None, "{ts}");
    }
}

#[test]
fn rfc3339_checks_seconds_and_zone_ranges() {
    // A leap second is accepted, anything above it is not.
    assert_eq!(rfc3339("1970-01-01T00:00:60Z"), Some((60, 0)));
    assert_eq!(rfc3339("1970-01-01T00:00:61Z"), None);
    assert_eq!(rfc3339("1970-01-02T00:00:00+23:59"), Some((60, 0)));
    assert_eq!(rfc3339("1970-01-01T00:00:00+24:00"), None);
    assert_eq!(rfc3339("1970-01-01T00:00:00-02:60"), None);
    assert_eq!(rfc3339("1970-01-01T00:00:00#02:00"), None);
    assert_eq!(rfc3339("  1970-01-01T00:00:00Z \n"), Some((0, 0)));
    assert_eq!(rfc3339("1969-12-31T23:59:59.25Z"), Some((-1, 250_000_000)));
}

#[test]
fn rfc3339_ms_cuts_the_fraction_and_refuses_times_before_1970() {
    assert_eq!(rfc3339_ms("1970-01-01T00:00:00Z"), Some(0));
    assert_eq!(rfc3339_ms("1970-01-01T00:00:01.9999Z"), Some(1_999));
    assert_eq!(rfc3339_ms("1970-01-01T00:00:00.000999Z"), Some(0));
    assert_eq!(
        rfc3339_ms("2026-03-14T09:21:40.512Z"),
        Some(1_773_480_100_512)
    );
    assert_eq!(rfc3339_ms("1969-12-31T23:59:59.500Z"), None);
    assert_eq!(rfc3339_ms("1970-01-01T00:30:00+01:00"), None);
    assert_eq!(rfc3339_ms("garbage"), None);
}

#[test]
fn days_from_civil_known_dates() {
    assert_eq!(days_from_civil(1970, 1, 1), 0);
    assert_eq!(days_from_civil(1969, 12, 31), -1);
    assert_eq!(days_from_civil(2000, 2, 29), 11_016);
    assert_eq!(days_from_civil(2000, 3, 1), 11_017);
    assert_eq!(days_from_civil(1900, 3, 1), -25_508);
    assert_eq!(days_from_civil(2024, 2, 29), 19_782);
}

#[test]
fn lstart_text_to_seconds() {
    assert_eq!(lstart_secs("Tue Nov 14 22:13:20 2023"), Some(1_700_000_000));
    assert_eq!(lstart_secs("Thu Jan  1 00:00:00 1970\n"), Some(0));
    assert_eq!(lstart_secs("Wed Dec 31 23:59:59 1969"), None);
    assert_eq!(lstart_secs("Tue Nov 14 22:13:60 2023"), Some(1_700_000_040));
}

#[test]
fn rfc3339_times() {
    /// `2026-03-01T09:30:00Z`.
    const T0: u64 = 1_772_357_400_000;
    let ms = rfc3339_ms;
    assert_eq!(ms("1970-01-01T00:00:00Z"), Some(0));
    assert_eq!(ms("2026-03-01T09:30:00Z"), Some(T0));
    assert_eq!(ms(" 2026-03-01t09:30:00z "), Some(T0));
    assert_eq!(ms("2026-03-01 09:30:00Z"), Some(T0));
    assert_eq!(ms("2026-03-01T09:30:00.250Z"), Some(T0 + 250));
    assert_eq!(ms("2026-03-01T09:30:00.5Z"), Some(T0 + 500));
    assert_eq!(ms("2026-03-01T09:30:00.123456789Z"), Some(T0 + 123));
    assert_eq!(ms("2026-03-01T11:30:00+02:00"), Some(T0));
    assert_eq!(ms("2026-03-01T04:00:00-05:30"), Some(T0));
    assert_eq!(ms("2026-02-28T23:30:00-10:00"), Some(T0));
    assert_eq!(ms("2024-02-29T00:00:00Z"), Some(1_709_164_800_000));
    let bad = [
        "",
        "2026-03-01",
        "2026-03-01T09:30Z",
        "2026-03-01X09:30:00Z",
        "2026-03-01T09:30:00",
        "2026-03-01T09:30:00.Z",
        "2026-03-01T09:30:00+0200",
        "2026-03-01T09:30:00+24:00",
        "2026-03-01T09:30:00+02:60",
        "2026-03-01T09:30:00#02:00",
        "2026-03-01T09:30:00Zjunk",
        "2026-13-01T09:30:00Z",
        "2026-00-01T09:30:00Z",
        "2026-03-32T09:30:00Z",
        "2026-03-01T24:00:00Z",
        "2026-03-01T09:60:00Z",
        "2026-03-01T09:30:61Z",
        "2026-3-01T09:30:00Z",
        "+026-03-01T09:30:00Z",
        "2026-03-01T09:30:00.9é",
        "1969-12-31T23:59:59Z",
        "1970-01-01T00:30:00+01:00",
    ];
    for raw in bad {
        assert_eq!(ms(raw), None, "{raw:?}");
    }
    // A leap second is accepted.
    assert_eq!(ms("2026-03-01T09:30:60Z"), Some(T0 + 60_000));
}
