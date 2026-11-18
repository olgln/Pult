//! Log lines for the app and the CLI: every line starts with a local timestamp,
//! `YYYY-MM-DD HH:MM:SS`, and goes to stderr.
//!
//! The local UTC offset is asked from `/bin/date +%z` once per process (no time-zone crate);
//! a daylight-saving switch during a run shifts later lines by an hour until restart.

use std::fmt::Display;
use std::process::Command;
use std::sync::OnceLock;
use std::time::{SystemTime, UNIX_EPOCH};

/// Writes one timestamped line to stderr.
pub fn log(message: impl Display) {
    eprintln!("{}", line(&message.to_string(), now_unix(), local_offset()));
}

/// The log line for `message` at `unix_secs`, shown in a zone `offset_secs` east of UTC.
pub fn line(message: &str, unix_secs: i64, offset_secs: i64) -> String {
    format!("{} {message}", timestamp(unix_secs + offset_secs))
}

/// Formats seconds since the epoch (already shifted to local time) as `YYYY-MM-DD HH:MM:SS`.
pub fn timestamp(local_secs: i64) -> String {
    let days = local_secs.div_euclid(86_400);
    let secs = local_secs.rem_euclid(86_400);
    let (year, month, day) = civil_from_days(days);
    format!(
        "{year:04}-{month:02}-{day:02} {:02}:{:02}:{:02}",
        secs / 3600,
        secs % 3600 / 60,
        secs % 60
    )
}

/// Parses the output of `date +%z`, e.g. `+0300` or `-0530`, into seconds east of UTC.
pub fn parse_offset(text: &str) -> Option<i64> {
    let text = text.trim();
    let (sign, digits) = match text.as_bytes().first()? {
        b'+' => (1, &text[1..]),
        b'-' => (-1, &text[1..]),
        _ => return None,
    };
    if digits.len() != 4 || !digits.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let hours: i64 = digits[..2].parse().ok()?;
    let minutes: i64 = digits[2..].parse().ok()?;
    Some(sign * (hours * 3600 + minutes * 60))
}

fn now_unix() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs() as i64)
}

fn local_offset() -> i64 {
    static OFFSET: OnceLock<i64> = OnceLock::new();
    *OFFSET.get_or_init(|| {
        Command::new("/bin/date")
            .arg("+%z")
            .output()
            .ok()
            .and_then(|out| parse_offset(&String::from_utf8_lossy(&out.stdout)))
            .unwrap_or(0)
    })
}

/// Year, month, day of the proleptic Gregorian calendar for days since 1970-01-01
/// (H. Hinnant's `civil_from_days`).
fn civil_from_days(days: i64) -> (i64, i64, i64) {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + i64::from(month <= 2);
    (year, month, day)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats_known_instants() {
        assert_eq!(timestamp(0), "1970-01-01 00:00:00");
        // 2026-01-01 12:00:00 UTC
        assert_eq!(timestamp(1_767_268_800), "2026-01-01 12:00:00");
        // A leap day.
        assert_eq!(timestamp(1_709_164_799), "2024-02-28 23:59:59");
        assert_eq!(timestamp(1_709_164_800), "2024-02-29 00:00:00");
        // Before the epoch.
        assert_eq!(timestamp(-1), "1969-12-31 23:59:59");
    }

    #[test]
    fn line_shifts_to_local_time_and_appends_the_message() {
        assert_eq!(
            line("terminal opened", 1_767_268_800, 3 * 3600),
            "2026-01-01 15:00:00 terminal opened"
        );
        assert_eq!(line("x", 0, -3600), "1969-12-31 23:00:00 x");
    }

    #[test]
    fn parses_offsets() {
        assert_eq!(parse_offset("+0300\n"), Some(10_800));
        assert_eq!(parse_offset("-0530"), Some(-19_800));
        assert_eq!(parse_offset("+0000"), Some(0));
        assert_eq!(parse_offset(""), None);
        assert_eq!(parse_offset("0300"), None);
        assert_eq!(parse_offset("+03"), None);
        assert_eq!(parse_offset("+03a0"), None);
    }

    #[test]
    fn local_offset_is_sane_and_cached() {
        let offset = local_offset();
        assert!(offset.abs() <= 14 * 3600, "{offset}");
        assert_eq!(local_offset(), offset);
        assert!(now_unix() > 1_700_000_000);
        // Smoke test: writes one line to the captured stderr.
        log("log test line");
    }
}
