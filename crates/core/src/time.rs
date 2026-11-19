//! The clock in milliseconds ([`now_ms`], [`unix_ms`]), calendar arithmetic ([`Civil`]) and
//! the two time formats Pult reads: RFC 3339 timestamps (history records) and
//! `ps -o lstart` text (process start times). Everything but [`now_ms`] is a pure function;
//! no time zones here (the local offset is `log::local_offset`).

use std::time::{SystemTime, UNIX_EPOCH};

/// The system clock in milliseconds since the Unix epoch; 0 before 1970.
pub fn now_ms() -> u64 {
    unix_ms(SystemTime::now()).unwrap_or(0)
}

/// `time` (a clock reading, a file's modification time) in milliseconds since the Unix
/// epoch; `None` before 1970, `u64::MAX` for a time too far ahead to count.
pub fn unix_ms(time: SystemTime) -> Option<u64> {
    let since = time.duration_since(UNIX_EPOCH).ok()?;
    Some(u64::try_from(since.as_millis()).unwrap_or(u64::MAX))
}

/// A moment as a date of the proleptic Gregorian calendar and a time of day, in whatever
/// zone its seconds were counted in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Civil {
    pub year: i64,
    /// 1 to 12.
    pub month: i64,
    /// 1 to 31.
    pub day: i64,
    pub hour: i64,
    pub minute: i64,
    pub second: i64,
}

impl Civil {
    /// The date and time `secs` seconds after 1970-01-01 00:00:00 (negative: before it).
    pub fn from_secs(secs: i64) -> Civil {
        let (year, month, day) = civil_from_days(secs.div_euclid(86_400));
        let clock = secs.rem_euclid(86_400);
        Civil {
            year,
            month,
            day,
            hour: clock / 3_600,
            minute: clock % 3_600 / 60,
            second: clock % 60,
        }
    }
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

/// Days since 1970-01-01 of a proleptic Gregorian date (Howard Hinnant's `days_from_civil`).
pub(crate) fn days_from_civil(year: i64, month: i64, day: i64) -> i64 {
    let year = if month <= 2 { year - 1 } else { year };
    let era = year.div_euclid(400);
    let year_of_era = year - era * 400;
    let day_of_year = (153 * ((month + 9) % 12) + 2) / 5 + day - 1;
    let day_of_era = year_of_era * 365 + year_of_era / 4 - year_of_era / 100 + day_of_year;
    era * 146_097 + day_of_era - 719_468
}

/// Parses `YYYY-MM-DDTHH:MM:SS[.fraction](Z|±HH:MM)` (surrounding whitespace allowed) into
/// UTC seconds since the Unix epoch (negative before 1970) and nanoseconds. `T` may also be
/// `t` or a space, `Z` may be `z`; a leap second (`:60`) is accepted.
pub(crate) fn rfc3339(raw: &str) -> Option<(i64, u32)> {
    let ts = raw.trim();
    let b = ts.as_bytes();
    if b.len() < 20
        || b[4] != b'-'
        || b[7] != b'-'
        || !matches!(b[10], b'T' | b't' | b' ')
        || b[13] != b':'
        || b[16] != b':'
    {
        return None;
    }
    let num = |from: usize, to: usize| digits(ts.get(from..to)?);
    let (year, month, day) = (num(0, 4)?, num(5, 7)?, num(8, 10)?);
    let (hour, minute, second) = (num(11, 13)?, num(14, 16)?, num(17, 19)?);
    let valid = (1..=12).contains(&month)
        && (1..=31).contains(&day)
        && hour < 24
        && minute < 60
        && second <= 60;
    if !valid {
        return None;
    }
    // Byte 19 follows the ASCII digits checked above, so it is a char boundary.
    let (nanos, zone) = fraction_nanos(&ts[19..])?;
    let clock = hour * 3_600 + minute * 60 + second;
    let secs = days_from_civil(year, month, day) * 86_400 + clock - zone_offset_secs(zone)?;
    Some((secs, nanos))
}

/// Milliseconds since the Unix epoch of an [`rfc3339`] time (the fraction cut, not rounded);
/// `None` for anything else or a time before 1970.
pub(crate) fn rfc3339_ms(raw: &str) -> Option<u64> {
    let (secs, nanos) = rfc3339(raw)?;
    u64::try_from(secs * 1_000 + i64::from(nanos / 1_000_000)).ok()
}

/// Parses `ps -o lstart` output in the C locale and UTC, e.g. `Thu Nov  2 07:05:09 2023`,
/// into seconds since the Unix epoch. Extra whitespace is allowed; years before 1970 and
/// anything else give `None`.
pub(crate) fn lstart_secs(raw: &str) -> Option<i64> {
    const MONTHS: [&str; 12] = [
        "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
    ];
    let parts: Vec<&str> = raw.split_whitespace().collect();
    let [_weekday, month, day, clock, year] = parts[..] else {
        return None;
    };
    let month = MONTHS.iter().position(|m| *m == month)? as i64 + 1;
    let day: i64 = day.parse().ok().filter(|d| (1..=31).contains(d))?;
    let year: i64 = year.parse().ok().filter(|y| (1970..=9999).contains(y))?;
    let clock: Vec<i64> = clock
        .split(':')
        .map(|n| n.parse().ok())
        .collect::<Option<_>>()?;
    let [h, m, s] = clock[..] else {
        return None;
    };
    if !(0..24).contains(&h) || !(0..60).contains(&m) || !(0..=60).contains(&s) {
        return None;
    }
    Some(days_from_civil(year, month, day) * 86_400 + h * 3_600 + m * 60 + s)
}

/// An unsigned decimal number made of ASCII digits only (no sign, no spaces).
fn digits(text: &str) -> Option<i64> {
    let all_digits = !text.is_empty() && text.bytes().all(|c| c.is_ascii_digit());
    all_digits.then(|| text.parse().ok())?
}

/// Splits an optional `.fraction` (at least one digit; digits past nanoseconds are dropped)
/// into nanoseconds and the rest of the text.
fn fraction_nanos(text: &str) -> Option<(u32, &str)> {
    let Some(fraction) = text.strip_prefix('.') else {
        return Some((0, text));
    };
    let len = fraction.bytes().take_while(u8::is_ascii_digit).count();
    if len == 0 {
        return None;
    }
    let kept = len.min(9);
    let nanos = fraction[..kept].parse::<u32>().ok()? * 10u32.pow((9 - kept) as u32);
    Some((nanos, &fraction[len..]))
}

/// The offset of `Z` or `±HH:MM` (hours below 24, minutes below 60) from UTC, in seconds.
fn zone_offset_secs(zone: &str) -> Option<i64> {
    let (sign, rest) = match zone.as_bytes() {
        [b'Z' | b'z'] => return Some(0),
        [b'+', rest @ ..] => (1, rest),
        [b'-', rest @ ..] => (-1, rest),
        _ => return None,
    };
    let &[h1, h2, b':', m1, m2] = rest else {
        return None;
    };
    let two = |hi: u8, lo: u8| {
        let both = hi.is_ascii_digit() && lo.is_ascii_digit();
        both.then(|| i64::from((hi - b'0') * 10 + (lo - b'0')))
    };
    let (hours, minutes) = (two(h1, h2)?, two(m1, m2)?);
    (hours < 24 && minutes < 60).then_some(sign * (hours * 3_600 + minutes * 60))
}

#[cfg(test)]
mod tests;
