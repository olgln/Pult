//! Merges the three sources Pult reads (the history index, the registry of running processes
//! and the tmux session list) into one row per conversation. Pure: no I/O, no clock.
//!
//! A row is live only when a registry entry that passed [`crate::registry::is_alive`] claims
//! it *and* its place is confirmed. Anything in between (liveness unknown, or a tmux session
//! the registry names but tmux does not list) is reported as [`SessionLiveness::Unknown`]: such
//! a row is never "not running", so nothing will offer to start a second copy of it.

use std::cmp::Reverse;
use std::collections::{BTreeMap, HashMap};
use std::path::Path;

use crate::index::IndexedSession;
use crate::model::{Place, ProcessKind, Session, SessionLiveness, Status};
use crate::registry::{Kind, Liveness, RegistryEntry};
use crate::tmux::SessionInfo;

/// The title of a session that has none of its own.
pub const UNTITLED: &str = "Untitled session";

/// The project name of a session with no folder at all.
pub const UNKNOWN_PROJECT: &str = "Unknown project";

/// Everything [`resolve`] merges.
#[derive(Debug, Clone, Copy)]
pub struct Sources<'a> {
    pub history: &'a [IndexedSession],
    /// Registry entries with their liveness, already computed by the caller.
    pub registry: &'a [(RegistryEntry, Liveness)],
    /// The tmux sessions; empty when tmux is not running.
    pub tmux: &'a [SessionInfo],
}

/// A registry entry that may run a conversation (alive or unknown, never dead).
#[derive(Debug, Clone, Copy)]
struct Claim<'a> {
    entry: &'a RegistryEntry,
    alive: bool,
}

/// Where the process of a claim runs, when that can be confirmed.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Located {
    place: Place,
    tmux_session: Option<String>,
}

/// One row per conversation, sorted by project, then newest activity first, then id.
pub fn resolve(sources: &Sources) -> Vec<Session> {
    let history = history_by_id(sources.history);
    let claims = claims_by_id(sources.registry);
    let names = ProjectNames::new(sources.history);
    let mut ids: Vec<&str> = history.keys().chain(claims.keys()).copied().collect();
    ids.sort_unstable();
    ids.dedup();
    let mut rows: Vec<Session> = ids
        .into_iter()
        .map(|id| {
            let claims = claims.get(id).map_or(&[][..], Vec::as_slice);
            build_row(id, history.get(id).copied(), claims, sources.tmux, &names)
        })
        .collect();
    rows.sort_by(|a, b| sort_key(a).cmp(&sort_key(b)));
    rows
}

/// The output order: project, then newest activity first, then id.
fn sort_key(row: &Session) -> (&str, Reverse<u64>, &str) {
    (&row.project, Reverse(row.since), &row.id)
}

/// One history file per conversation; when two files share an id, the newest wins.
fn history_by_id(history: &[IndexedSession]) -> HashMap<&str, &IndexedSession> {
    let mut by_id: HashMap<&str, &IndexedSession> = HashMap::new();
    for item in history {
        let slot = by_id.entry(&item.session_id).or_insert(item);
        if history_rank(item) > history_rank(slot) {
            *slot = item;
        }
    }
    by_id
}

/// How recent a history file is, with the path as a deterministic tie-break.
fn history_rank(item: &IndexedSession) -> (Option<u64>, u64, &Path) {
    let last = item.meta.last_timestamp.as_deref().and_then(rfc3339_ms);
    (last, item.mtime_ms, &item.path)
}

/// The claims on each conversation, the one the row describes first. Dead entries and
/// entries without a session id claim nothing.
fn claims_by_id(registry: &[(RegistryEntry, Liveness)]) -> BTreeMap<&str, Vec<Claim<'_>>> {
    let mut by_id: BTreeMap<&str, Vec<Claim>> = BTreeMap::new();
    for (entry, liveness) in registry {
        let alive = match liveness {
            Liveness::Alive => true,
            Liveness::Unknown => false,
            Liveness::Dead => continue,
        };
        if let Some(id) = entry.session_id.as_deref() {
            by_id.entry(id).or_default().push(Claim { entry, alive });
        }
    }
    for claims in by_id.values_mut() {
        claims.sort_by_key(|c| (Reverse(c.alive), Reverse(c.entry.updated_at), c.entry.pid));
    }
    by_id
}

/// Builds the row of one conversation from what each source knows about it.
fn build_row(
    id: &str,
    history: Option<&IndexedSession>,
    claims: &[Claim],
    tmux: &[SessionInfo],
    names: &ProjectNames,
) -> Session {
    let primary = claims.first();
    let located = primary.and_then(|c| locate(c.entry, tmux));
    let liveness = row_liveness(primary, located.as_ref());
    let live_name = primary
        .filter(|_| liveness == SessionLiveness::Alive)
        .and_then(|c| c.entry.name.as_deref());
    let cwd = history
        .and_then(|h| h.meta.cwd.clone())
        .or_else(|| primary.and_then(|c| c.entry.cwd.clone()));
    Session {
        id: id.to_string(),
        title: title(history, live_name),
        project: names.name(cwd.as_deref(), history.map(|h| h.project_dir.as_str())),
        cwd,
        branch: history.and_then(|h| h.meta.git_branch.clone()),
        status: row_status(primary),
        since: last_activity(history, claims),
        place: located.as_ref().map(|l| l.place),
        doing: None,
        error: None,
        liveness,
        conflict: claims.len() > 1,
        pids: claims.iter().map(|c| c.entry.pid).collect(),
        tmux_session: located.and_then(|l| l.tmux_session),
        kind: primary.map(|c| process_kind(&c.entry.kind)),
    }
}

/// Where an entry's process runs; `None` when it names a tmux session tmux does not list.
fn locate(entry: &RegistryEntry, tmux: &[SessionInfo]) -> Option<Located> {
    let Some(location) = &entry.tmux else {
        let place = match entry.kind {
            Kind::Background => Place::Background,
            _ => Place::Terminal,
        };
        return Some(Located {
            place,
            tmux_session: None,
        });
    };
    let session = tmux.iter().find(|s| s.name == location.session)?;
    let place = if session.is_owned() {
        Place::Pult
    } else {
        Place::External
    };
    Some(Located {
        place,
        tmux_session: Some(session.name.clone()),
    })
}

/// Alive only when the describing claim is alive and its place is confirmed.
fn row_liveness(primary: Option<&Claim>, located: Option<&Located>) -> SessionLiveness {
    match (primary, located) {
        (None, _) => SessionLiveness::NotRunning,
        (Some(claim), Some(_)) if claim.alive => SessionLiveness::Alive,
        (Some(_), _) => SessionLiveness::Unknown,
    }
}

/// The status without hooks: the registry's `busy` is Working, any other claim is Idle.
fn row_status(primary: Option<&Claim>) -> Status {
    match primary {
        None => Status::NotRunning,
        Some(claim) if claim.entry.status.as_deref() == Some("busy") => Status::Working,
        Some(_) => Status::Idle,
    }
}

fn process_kind(kind: &Kind) -> ProcessKind {
    match kind {
        Kind::Interactive => ProcessKind::Interactive,
        Kind::Background => ProcessKind::Background,
        Kind::Unknown(_) => ProcessKind::Other,
    }
}

/// The first usable title: custom, the live process's name, generated, first prompt.
fn title(history: Option<&IndexedSession>, live_name: Option<&str>) -> String {
    let meta = history.map(|h| &h.meta);
    [
        meta.and_then(|m| m.custom_title.as_deref()),
        live_name,
        meta.and_then(|m| m.ai_title.as_deref()),
        meta.and_then(|m| m.first_prompt.as_deref()),
    ]
    .into_iter()
    .flatten()
    .find_map(one_line)
    .unwrap_or_else(|| UNTITLED.to_string())
}

/// The text on one line with runs of whitespace collapsed; `None` when nothing is left.
fn one_line(text: &str) -> Option<String> {
    let line = text.split_whitespace().collect::<Vec<_>>().join(" ");
    (!line.is_empty()).then_some(line)
}

/// The newest of the history's last record and the claims' registry times; the file's
/// modification time when none of them is known; 0 when nothing is.
fn last_activity(history: Option<&IndexedSession>, claims: &[Claim]) -> u64 {
    let from_history = history
        .and_then(|h| h.meta.last_timestamp.as_deref())
        .and_then(rfc3339_ms);
    let from_registry = claims
        .iter()
        .flat_map(|c| [c.entry.status_updated_at, c.entry.updated_at]);
    std::iter::once(from_history)
        .chain(from_registry)
        .flatten()
        .max()
        .or_else(|| history.map(|h| h.mtime_ms))
        .unwrap_or(0)
}

/// Project display names. A history file without a folder borrows the name of another file
/// in the same project folder, so one project never shows under two names.
struct ProjectNames {
    by_dir: HashMap<String, String>,
}

impl ProjectNames {
    fn new(history: &[IndexedSession]) -> ProjectNames {
        let mut cwds: HashMap<&str, &str> = HashMap::new();
        for item in history {
            if let Some(cwd) = item.meta.cwd.as_deref() {
                let slot = cwds.entry(&item.project_dir).or_insert(cwd);
                *slot = (*slot).min(cwd);
            }
        }
        let by_dir = cwds
            .into_iter()
            .map(|(dir, cwd)| (dir.to_string(), folder_name(cwd)))
            .collect();
        ProjectNames { by_dir }
    }

    /// The name for a folder, else for a dashed project folder, else [`UNKNOWN_PROJECT`].
    fn name(&self, cwd: Option<&str>, project_dir: Option<&str>) -> String {
        match (cwd, project_dir) {
            (Some(cwd), _) => folder_name(cwd),
            (None, Some(dir)) => self
                .by_dir
                .get(dir)
                .cloned()
                .unwrap_or_else(|| dir.to_string()),
            (None, None) => UNKNOWN_PROJECT.to_string(),
        }
    }
}

/// The last component of a path; the path itself when it has none (`/`).
fn folder_name(cwd: &str) -> String {
    Path::new(cwd)
        .file_name()
        .map_or(cwd.to_string(), |n| n.to_string_lossy().into_owned())
}

/// Milliseconds since the Unix epoch of an RFC 3339 time such as `2026-03-01T09:30:00.250Z`
/// or `2026-03-01T11:30:00+02:00`; `None` for anything else or a time before 1970.
fn rfc3339_ms(raw: &str) -> Option<u64> {
    let raw = raw.trim();
    if !raw.is_ascii() {
        return None;
    }
    let rest = raw.get(10..)?.strip_prefix(['T', 't', ' '])?;
    let [year, month, day] = numbers(raw.get(..10)?, '-')?;
    let [hour, minute, second] = numbers(rest.get(..8)?, ':')?;
    let (millis, zone) = fraction_ms(rest.get(8..)?)?;
    let valid = (1..=12).contains(&month)
        && (1..=31).contains(&day)
        && hour < 24
        && minute < 60
        && second <= 60;
    if !valid {
        return None;
    }
    let secs = days_from_civil(year, month, day) * 86_400 + hour * 3_600 + minute * 60 + second
        - zone_offset_secs(zone)?;
    u64::try_from(secs * 1_000 + millis).ok()
}

/// `N` unsigned decimal numbers separated by `sep`.
fn numbers<const N: usize>(text: &str, sep: char) -> Option<[i64; N]> {
    let parsed: Vec<i64> = text
        .split(sep)
        .map(|part| {
            let digits = !part.is_empty() && part.bytes().all(|b| b.is_ascii_digit());
            digits.then(|| part.parse().ok()).flatten()
        })
        .collect::<Option<_>>()?;
    parsed.try_into().ok()
}

/// Splits an optional `.fraction` into milliseconds and the rest.
fn fraction_ms(text: &str) -> Option<(i64, &str)> {
    let Some(fraction) = text.strip_prefix('.') else {
        return Some((0, text));
    };
    let digits = fraction.bytes().take_while(u8::is_ascii_digit).count();
    if digits == 0 {
        return None;
    }
    let millis: String = fraction[..digits]
        .chars()
        .chain("000".chars())
        .take(3)
        .collect();
    Some((millis.parse().ok()?, &fraction[digits..]))
}

/// The offset of `Z` or `±HH:MM` from UTC, in seconds.
fn zone_offset_secs(zone: &str) -> Option<i64> {
    if zone.eq_ignore_ascii_case("z") {
        return Some(0);
    }
    let sign = match zone.as_bytes().first()? {
        b'+' => 1,
        b'-' => -1,
        _ => return None,
    };
    let [hours, minutes] = numbers(&zone[1..], ':')?;
    (hours < 24 && minutes < 60).then_some(sign * (hours * 3_600 + minutes * 60))
}

/// Days from 1970-01-01 to the given date in the proleptic Gregorian calendar
/// (Howard Hinnant's `days_from_civil`).
fn days_from_civil(year: i64, month: i64, day: i64) -> i64 {
    let y = if month <= 2 { year - 1 } else { year };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let mp = (month + 9) % 12;
    let doy = (153 * mp + 2) / 5 + day - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Doing;
    use crate::registry::TmuxLocation;
    use crate::transcript::TranscriptMeta;
    use std::path::PathBuf;

    const ID_A: &str = "0a1b2c3d-1111-4aaa-8bbb-000000000001";
    const ID_B: &str = "0a1b2c3d-2222-4aaa-8bbb-000000000002";
    const ID_C: &str = "0a1b2c3d-3333-4aaa-8bbb-000000000003";
    const DIR: &str = "-home-dev-acme-api";
    const CWD: &str = "/home/dev/acme-api";
    /// `2026-03-01T09:30:00Z`.
    const T0: u64 = 1_772_357_400_000;

    fn history(id: &str) -> IndexedSession {
        IndexedSession {
            session_id: id.to_string(),
            project_dir: DIR.to_string(),
            path: PathBuf::from(format!("/projects/{DIR}/{id}.jsonl")),
            size: 100,
            mtime_ms: 5,
            meta: TranscriptMeta {
                cwd: Some(CWD.to_string()),
                git_branch: Some("main".to_string()),
                ai_title: Some("Fix the login flow".to_string()),
                last_timestamp: Some("2026-03-01T09:30:00Z".to_string()),
                records: 3,
                ..TranscriptMeta::default()
            },
        }
    }

    fn entry(pid: u32, id: Option<&str>) -> RegistryEntry {
        RegistryEntry {
            pid,
            conflicting_pid: None,
            proc_start: Some("Sun Mar  1 09:00:00 2026".to_string()),
            session_id: id.map(str::to_string),
            cwd: Some(CWD.to_string()),
            kind: Kind::Interactive,
            status: Some("idle".to_string()),
            status_updated_at: None,
            name: None,
            tmux: None,
            job_id: None,
            updated_at: None,
        }
    }

    fn in_tmux(mut e: RegistryEntry, session: &str) -> RegistryEntry {
        e.tmux = TmuxLocation::parse(&format!("{session}:@1.%1"));
        e
    }

    fn tmux(name: &str, owned: bool) -> SessionInfo {
        SessionInfo {
            name: name.to_string(),
            attached: 0,
            owned_option: owned,
        }
    }

    fn run(
        history: &[IndexedSession],
        registry: &[(RegistryEntry, Liveness)],
        tmux: &[SessionInfo],
    ) -> Vec<Session> {
        resolve(&Sources {
            history,
            registry,
            tmux,
        })
    }

    /// The one row for a single history file and a single registry entry.
    fn one(e: RegistryEntry, liveness: Liveness, tmux: &[SessionInfo]) -> Session {
        let rows = run(&[history(ID_A)], &[(e, liveness)], tmux);
        assert_eq!(rows.len(), 1);
        rows.into_iter().next().unwrap()
    }

    #[test]
    fn history_alone_is_not_running() {
        let rows = run(&[history(ID_A)], &[], &[]);
        assert_eq!(rows.len(), 1);
        let row = &rows[0];
        assert_eq!(row.id, ID_A);
        assert_eq!(row.title, "Fix the login flow");
        assert_eq!(row.project, "acme-api");
        assert_eq!(row.cwd.as_deref(), Some(CWD));
        assert_eq!(row.branch.as_deref(), Some("main"));
        assert_eq!(row.status, Status::NotRunning);
        assert_eq!(row.liveness, SessionLiveness::NotRunning);
        assert_eq!(row.since, T0);
        assert_eq!(row.place, None);
        assert_eq!(row.kind, None);
        assert!(row.pids.is_empty());
        assert!(!row.conflict);
    }

    #[test]
    fn alive_in_an_owned_tmux_session_is_in_pult() {
        let row = one(
            in_tmux(entry(10, Some(ID_A)), "pult-1"),
            Liveness::Alive,
            &[tmux("pult-1", true)],
        );
        assert_eq!(row.status, Status::Idle);
        assert_eq!(row.liveness, SessionLiveness::Alive);
        assert_eq!(row.place, Some(Place::Pult));
        assert_eq!(row.tmux_session.as_deref(), Some("pult-1"));
        assert_eq!(row.pids, [10]);
        assert_eq!(row.kind, Some(ProcessKind::Interactive));
    }

    #[test]
    fn busy_is_working_and_other_statuses_are_idle() {
        let mut busy = entry(10, Some(ID_A));
        busy.status = Some("busy".to_string());
        assert_eq!(one(busy, Liveness::Alive, &[]).status, Status::Working);
        for status in [None, Some("idle"), Some("thinking-hard")] {
            let mut e = entry(10, Some(ID_A));
            e.status = status.map(str::to_string);
            assert_eq!(one(e, Liveness::Alive, &[]).status, Status::Idle);
        }
    }

    #[test]
    fn a_tmux_session_pult_did_not_start_is_external() {
        // Owned needs both the prefix and the option.
        for info in [
            tmux("work", false),
            tmux("pult-2", false),
            tmux("work", true),
        ] {
            let name = info.name.clone();
            let row = one(
                in_tmux(entry(10, Some(ID_A)), &name),
                Liveness::Alive,
                &[info],
            );
            assert_eq!(row.place, Some(Place::External), "{name}");
            assert_eq!(row.tmux_session, Some(name));
            assert_eq!(row.liveness, SessionLiveness::Alive);
        }
    }

    #[test]
    fn outside_tmux_is_a_terminal_or_a_background_job() {
        let row = one(
            entry(10, Some(ID_A)),
            Liveness::Alive,
            &[tmux("pult-1", true)],
        );
        assert_eq!(row.place, Some(Place::Terminal));
        assert_eq!(row.tmux_session, None);
        assert_eq!(row.liveness, SessionLiveness::Alive);

        let mut job = entry(10, Some(ID_A));
        job.kind = Kind::Background;
        let row = one(job, Liveness::Alive, &[]);
        assert_eq!(row.place, Some(Place::Background));
        assert_eq!(row.kind, Some(ProcessKind::Background));

        let mut odd = entry(10, Some(ID_A));
        odd.kind = Kind::Unknown("daemon".to_string());
        let row = one(odd, Liveness::Alive, &[]);
        assert_eq!(row.place, Some(Place::Terminal));
        assert_eq!(row.kind, Some(ProcessKind::Other));
    }

    #[test]
    fn a_tmux_session_missing_from_the_list_is_uncertain() {
        let mut e = in_tmux(entry(10, Some(ID_A)), "pult-9");
        e.name = Some("registry name".to_string());
        e.status = Some("busy".to_string());
        for list in [vec![], vec![tmux("pult-1", true)]] {
            let row = one(e.clone(), Liveness::Alive, &list);
            assert_eq!(row.liveness, SessionLiveness::Unknown);
            assert_eq!(row.status, Status::Working);
            assert_eq!(row.place, None);
            assert_eq!(row.tmux_session, None);
            assert_eq!(row.pids, [10]);
            // The name of a process Pult cannot place is not trusted.
            assert_eq!(row.title, "Fix the login flow");
        }
    }

    #[test]
    fn unknown_liveness_is_uncertain_never_not_running() {
        let mut e = entry(10, Some(ID_A));
        e.name = Some("registry name".to_string());
        let row = one(e, Liveness::Unknown, &[]);
        assert_eq!(row.liveness, SessionLiveness::Unknown);
        assert_ne!(row.status, Status::NotRunning);
        assert_eq!(row.status, Status::Idle);
        assert_eq!(row.pids, [10]);
        assert_eq!(row.place, Some(Place::Terminal));
        assert_eq!(row.title, "Fix the login flow");
    }

    #[test]
    fn dead_entries_are_ignored() {
        let mut e = entry(10, Some(ID_A));
        e.status = Some("busy".to_string());
        e.updated_at = Some(T0 + 60_000);
        let row = one(e, Liveness::Dead, &[]);
        assert_eq!(row.status, Status::NotRunning);
        assert_eq!(row.liveness, SessionLiveness::NotRunning);
        assert_eq!(row.since, T0);
        assert!(row.pids.is_empty());
        // A dead entry without history makes no row.
        assert!(run(&[], &[(entry(11, Some(ID_B)), Liveness::Dead)], &[]).is_empty());
    }

    #[test]
    fn an_entry_without_a_session_id_makes_no_row() {
        let registry = [
            (entry(10, None), Liveness::Alive),
            (entry(11, None), Liveness::Unknown),
        ];
        assert!(run(&[], &registry, &[]).is_empty());
        let rows = run(&[history(ID_A)], &registry, &[]);
        assert_eq!(rows.len(), 1);
        assert!(rows[0].pids.is_empty());
    }

    #[test]
    fn a_brand_new_session_comes_from_the_registry_alone() {
        let mut e = in_tmux(entry(10, Some(ID_B)), "pult-3");
        e.name = Some("  new\n session ".to_string());
        e.updated_at = Some(T0 + 1_000);
        e.cwd = Some("/home/dev/acme-web".to_string());
        let rows = run(&[], &[(e, Liveness::Alive)], &[tmux("pult-3", true)]);
        assert_eq!(rows.len(), 1);
        let row = &rows[0];
        assert_eq!(row.id, ID_B);
        assert_eq!(row.title, "new session");
        assert_eq!(row.project, "acme-web");
        assert_eq!(row.cwd.as_deref(), Some("/home/dev/acme-web"));
        assert_eq!(row.branch, None);
        assert_eq!(row.since, T0 + 1_000);
        assert_eq!(row.liveness, SessionLiveness::Alive);
        assert_eq!(row.place, Some(Place::Pult));

        // Nothing but an id: untitled, unknown project, no time.
        let mut bare = entry(11, Some(ID_C));
        bare.cwd = None;
        let rows = run(&[], &[(bare, Liveness::Unknown)], &[]);
        assert_eq!(rows[0].title, UNTITLED);
        assert_eq!(rows[0].project, UNKNOWN_PROJECT);
        assert_eq!(rows[0].since, 0);
        assert_eq!(rows[0].liveness, SessionLiveness::Unknown);
    }

    #[test]
    fn two_alive_claims_keep_both_with_the_newest_first() {
        let mut old = in_tmux(entry(10, Some(ID_A)), "work");
        old.updated_at = Some(T0 + 1_000);
        let mut new = entry(20, Some(ID_A));
        new.updated_at = Some(T0 + 2_000);
        new.status = Some("busy".to_string());
        let registry = [(old, Liveness::Alive), (new, Liveness::Alive)];
        let rows = run(&[history(ID_A)], &registry, &[tmux("work", false)]);
        assert_eq!(rows.len(), 1);
        let row = &rows[0];
        assert!(row.conflict);
        assert_eq!(row.pids, [20, 10]);
        assert_eq!(row.status, Status::Working);
        assert_eq!(row.place, Some(Place::Terminal));
        assert_eq!(row.since, T0 + 2_000);
    }

    #[test]
    fn an_alive_claim_describes_the_row_before_a_newer_unknown_one() {
        let mut alive = entry(10, Some(ID_A));
        alive.updated_at = Some(T0 + 1_000);
        let mut unsure = entry(20, Some(ID_A));
        unsure.updated_at = Some(T0 + 9_000);
        unsure.status = Some("busy".to_string());
        let registry = [(unsure, Liveness::Unknown), (alive, Liveness::Alive)];
        let row = &run(&[history(ID_A)], &registry, &[])[0];
        assert!(row.conflict);
        assert_eq!(row.pids, [10, 20]);
        assert_eq!(row.liveness, SessionLiveness::Alive);
        assert_eq!(row.status, Status::Idle);
        assert_eq!(row.since, T0 + 9_000);
    }

    #[test]
    fn equal_claims_are_ordered_by_pid() {
        let registry = [
            (entry(30, Some(ID_A)), Liveness::Alive),
            (entry(20, Some(ID_A)), Liveness::Alive),
        ];
        assert_eq!(run(&[], &registry, &[])[0].pids, [20, 30]);
    }

    #[test]
    fn title_priority() {
        let named = |name: Option<&str>| {
            let mut e = entry(10, Some(ID_A));
            e.name = name.map(str::to_string);
            e
        };
        let with = |custom: Option<&str>, ai: Option<&str>, prompt: Option<&str>| {
            let mut h = history(ID_A);
            h.meta.custom_title = custom.map(str::to_string);
            h.meta.ai_title = ai.map(str::to_string);
            h.meta.first_prompt = prompt.map(str::to_string);
            h
        };
        let title = |h: IndexedSession, e: RegistryEntry, liveness| {
            run(&[h], &[(e, liveness)], &[]).remove(0).title
        };
        let all = || with(Some("Custom"), Some("Ai"), Some("Prompt"));
        assert_eq!(title(all(), named(Some("Name")), Liveness::Alive), "Custom");
        let no_custom = || with(None, Some("Ai"), Some("Prompt"));
        assert_eq!(
            title(no_custom(), named(Some("Name")), Liveness::Alive),
            "Name"
        );
        assert_eq!(
            title(no_custom(), named(Some("Name")), Liveness::Dead),
            "Ai"
        );
        assert_eq!(title(no_custom(), named(None), Liveness::Alive), "Ai");
        let prompt_only = with(None, None, Some("  add a\n\thealth check  "));
        assert_eq!(
            title(prompt_only, named(None), Liveness::Alive),
            "add a health check"
        );
        // Blank candidates are skipped.
        let blank = with(Some("  "), Some("\n"), Some("Prompt"));
        assert_eq!(title(blank, named(Some(" \t ")), Liveness::Alive), "Prompt");
        let nothing = with(None, None, None);
        assert_eq!(title(nothing, named(None), Liveness::Alive), UNTITLED);
    }

    #[test]
    fn project_names() {
        let at = |id: &str, dir: &str, cwd: Option<&str>| {
            let mut h = history(id);
            h.project_dir = dir.to_string();
            h.meta.cwd = cwd.map(str::to_string);
            h
        };
        let rows = run(
            &[
                at(ID_A, DIR, Some("/home/dev/acme-api/")),
                at(ID_B, DIR, None),
                at(ID_C, "-srv-data", None),
                at("root", "-", Some("/")),
            ],
            &[],
            &[],
        );
        let project = |id: &str| rows.iter().find(|r| r.id == id).unwrap().project.clone();
        assert_eq!(project(ID_A), "acme-api");
        // No folder of its own: the name another file of the project folder gives.
        assert_eq!(project(ID_B), "acme-api");
        // No folder anywhere in the project folder: the dashed folder name.
        assert_eq!(project(ID_C), "-srv-data");
        assert_eq!(project("root"), "/");
        assert_eq!(rows.iter().find(|r| r.id == ID_B).unwrap().cwd, None);
    }

    #[test]
    fn a_project_folder_borrows_the_smallest_folder_name_seen() {
        let at = |id: &str, cwd: Option<&str>| {
            let mut h = history(id);
            h.meta.cwd = cwd.map(str::to_string);
            h
        };
        let history = [
            at(ID_A, Some("/home/dev/acme-api/web")),
            at(ID_B, Some("/home/dev/acme-api")),
            at(ID_C, None),
        ];
        let rows = run(&history, &[], &[]);
        let project = |id: &str| rows.iter().find(|r| r.id == id).unwrap().project.clone();
        assert_eq!(project(ID_A), "web");
        assert_eq!(project(ID_B), "acme-api");
        assert_eq!(project(ID_C), "acme-api");
    }

    #[test]
    fn the_registry_folder_is_used_when_the_history_has_none() {
        let mut h = history(ID_A);
        h.meta.cwd = None;
        let mut e = entry(10, Some(ID_A));
        e.cwd = Some("/home/dev/acme-jobs".to_string());
        let row = &run(&[h], &[(e, Liveness::Alive)], &[])[0];
        assert_eq!(row.project, "acme-jobs");
        assert_eq!(row.cwd.as_deref(), Some("/home/dev/acme-jobs"));
    }

    #[test]
    fn the_same_folder_gives_the_same_project_name() {
        let mut other = history(ID_B);
        other.project_dir = "-elsewhere".to_string();
        let mut e = entry(10, Some(ID_C));
        e.cwd = Some(CWD.to_string());
        let rows = run(&[history(ID_A), other], &[(e, Liveness::Alive)], &[]);
        assert_eq!(rows.len(), 3);
        assert!(rows.iter().all(|r| r.project == "acme-api"));
    }

    #[test]
    fn last_activity_is_the_newest_time_of_any_source() {
        let mut e = entry(10, Some(ID_A));
        e.status_updated_at = Some(T0 + 5_000);
        e.updated_at = Some(T0 + 3_000);
        assert_eq!(one(e.clone(), Liveness::Alive, &[]).since, T0 + 5_000);
        e.status_updated_at = Some(T0 - 5_000);
        assert_eq!(one(e.clone(), Liveness::Alive, &[]).since, T0 + 3_000);
        e.updated_at = None;
        assert_eq!(one(e, Liveness::Alive, &[]).since, T0);

        // No time anywhere: the file's modification time.
        let mut h = history(ID_A);
        h.meta.last_timestamp = Some("not a time".to_string());
        assert_eq!(run(&[h], &[], &[])[0].since, 5);
    }

    #[test]
    fn rfc3339_times() {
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

    #[test]
    fn duplicate_history_files_make_one_row_from_the_newest() {
        let mut older = history(ID_A);
        older.meta.ai_title = Some("Older".to_string());
        older.meta.last_timestamp = Some("2026-02-01T00:00:00Z".to_string());
        let mut newer = history(ID_A);
        newer.path = PathBuf::from("/projects/-moved/a.jsonl");
        newer.meta.ai_title = Some("Newer".to_string());
        for history in [[older.clone(), newer.clone()], [newer, older]] {
            let rows = run(&history, &[], &[]);
            assert_eq!(rows.len(), 1);
            assert_eq!(rows[0].title, "Newer");
            assert_eq!(rows[0].since, T0);
        }
    }

    #[test]
    fn rows_are_ordered_by_project_then_newest_then_id() {
        let at = |id: &str, cwd: &str, time: &str| {
            let mut h = history(id);
            h.meta.cwd = Some(cwd.to_string());
            h.meta.last_timestamp = Some(time.to_string());
            h
        };
        let history = [
            at("d", "/home/dev/acme-web", "2026-03-01T12:00:00Z"),
            at("c", CWD, "2026-03-01T08:00:00Z"),
            at("b", CWD, "2026-03-01T10:00:00Z"),
            at("a", CWD, "2026-03-01T10:00:00Z"),
        ];
        let ids: Vec<String> = run(&history, &[], &[]).into_iter().map(|r| r.id).collect();
        assert_eq!(ids, ["a", "b", "c", "d"]);
        let reversed: Vec<IndexedSession> = history.into_iter().rev().collect();
        let again: Vec<String> = run(&reversed, &[], &[]).into_iter().map(|r| r.id).collect();
        assert_eq!(again, ids);
    }

    /// The fields of `Session` in `ui/src/lib/session.ts`.
    const UI_FIELDS: [&str; 9] = [
        "id", "title", "project", "branch", "status", "since", "place", "doing", "error",
    ];

    #[test]
    fn serializes_with_the_ui_field_names() {
        let mut e = in_tmux(entry(4242, Some(ID_A)), "pult-1");
        e.status = Some("busy".to_string());
        e.status_updated_at = Some(T0 + 1_000);
        let row = one(e, Liveness::Alive, &[tmux("pult-1", true)]);
        let json = serde_json::to_value(&row).unwrap();
        let expected = serde_json::json!({
            "id": ID_A,
            "title": "Fix the login flow",
            "project": "acme-api",
            "cwd": CWD,
            "branch": "main",
            "status": "working",
            "since": T0 + 1_000,
            "place": "pult",
            "doing": null,
            "error": null,
            "liveness": "alive",
            "conflict": false,
            "pids": [4242],
            "tmuxSession": "pult-1",
            "kind": "interactive",
        });
        assert_eq!(json, expected);
        let object = json.as_object().unwrap();
        for field in UI_FIELDS {
            assert!(object.contains_key(field), "missing {field}");
        }
        let back: Session = serde_json::from_value(json).unwrap();
        assert_eq!(back, row);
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
}
