//! Text for sessions: one row of `pult list` (status, place, project, title cut to
//! [`TITLE_WIDTH`], last activity) and the pieces the picker shares with it ([`cut`],
//! [`status_name`], [`place_tag`], [`age`]).

use pult_core::sessions::{Place, Session, Status};

/// Longest title printed by `pult list`, in characters.
const TITLE_WIDTH: usize = 60;

/// One line of `pult list`.
pub fn list_line(s: &Session) -> String {
    format!(
        "{:<11}  {:<10}  {}  {}  {}",
        status_name(s.status),
        place_tag(s.place),
        s.project,
        cut(&s.title, TITLE_WIDTH),
        iso_time(s.since)
    )
}

/// The text cut to `width` characters (at least 1), with `…` marking a cut.
pub fn cut(text: &str, width: usize) -> String {
    if text.chars().count() <= width {
        return text.to_string();
    }
    let mut out: String = text.chars().take(width - 1).collect();
    out.push('…');
    out
}

pub fn status_name(status: Status) -> &'static str {
    match status {
        Status::Working => "working",
        Status::NeedsYou => "needs_you",
        Status::Done => "done",
        Status::Idle => "idle",
        Status::Error => "error",
        Status::NotRunning => "not_running",
    }
}

/// The place tag; `-` when nothing runs or the place is not confirmed.
pub fn place_tag(place: Option<Place>) -> &'static str {
    match place {
        None => "-",
        Some(Place::Pult) => "pult",
        Some(Place::External) => "external",
        Some(Place::Terminal) => "terminal",
        Some(Place::Background) => "background",
    }
}

/// How long ago `since` was at `now_ms`, short: `now` under a minute (or in the future),
/// then `12m`, `5h`, `3d`; `-` for 0 (unknown).
pub fn age(since: u64, now_ms: u64) -> String {
    if since == 0 {
        return "-".to_string();
    }
    let minutes = now_ms.saturating_sub(since) / 60_000;
    match minutes {
        0 => "now".to_string(),
        1..60 => format!("{minutes}m"),
        60..1440 => format!("{}h", minutes / 60),
        _ => format!("{}d", minutes / 1440),
    }
}

/// Milliseconds since the epoch as UTC ISO 8601 to the second; `-` for 0 (unknown).
fn iso_time(ms: u64) -> String {
    if ms == 0 {
        return "-".to_string();
    }
    let secs = i64::try_from(ms / 1000).unwrap_or(i64::MAX);
    format!("{}Z", pult_core::log::timestamp(secs).replacen(' ', "T", 1))
}

#[cfg(test)]
mod tests;
