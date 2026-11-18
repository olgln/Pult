//! Reads Claude Code's registry of running processes (`~/.claude/sessions/`) and says which
//! entries belong to a process that is really still alive.
//!
//! Every running Claude Code process writes one `<pid>.json` file there. The format is
//! internal and undocumented, so parsing is lenient: unknown fields are ignored, a field of
//! an unexpected type reads as absent, and a file that is not a JSON object is skipped.
//!
//! The same folder holds `<pid>.<hex>.key` files with secrets. This module never opens,
//! reads or stats them: the only files it opens are those whose name is exactly
//! `<digits>.json`, decided from the name alone.
//!
//! A pid can be reused by an unrelated process after Claude Code exits and leaves its file
//! behind, so "alive" needs the pid to exist *and* its start time to match the `procStart`
//! the file recorded. `procStart` is the text `ps -o lstart` prints with `TZ=UTC` and the C
//! locale, e.g. `Tue Nov 14 22:13:20 2023` (one-second resolution); [`SystemProcesses`] asks
//! `/bin/ps` the same question the same way.

use std::ffi::OsStr;
use std::fs;
use std::io;
use std::path::Path;
use std::process::{Command, Stdio};

use serde_json::{Map, Value};

/// Files larger than this are not registry entries (real ones are about 1 KiB).
const MAX_FILE_BYTES: u64 = 64 * 1024;

/// Start times this many seconds apart or closer count as the same process start.
pub const START_TOLERANCE_SECS: i64 = 1;

/// What kind of Claude Code process wrote the entry.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Kind {
    /// `interactive`: a terminal session.
    Interactive,
    /// `bg`: a background job.
    Background,
    /// Any other value, as written; an empty string when the field is missing.
    Unknown(String),
}

impl Kind {
    fn parse(raw: Option<&str>) -> Kind {
        match raw {
            Some("interactive") => Kind::Interactive,
            Some("bg") => Kind::Background,
            other => Kind::Unknown(other.unwrap_or_default().to_string()),
        }
    }
}

/// Where in tmux the process runs, parsed from `session:@window.%pane`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TmuxLocation {
    /// The session name, e.g. `work`.
    pub session: String,
    /// The window id with its `@`, e.g. `@3`.
    pub window: String,
    /// The pane id with its `%`, e.g. `%7`.
    pub pane: String,
}

impl TmuxLocation {
    /// Parses `session:@window.%pane`; anything else gives `None`. tmux forbids `:` and `.`
    /// in session names, so the split is unambiguous.
    pub fn parse(raw: &str) -> Option<TmuxLocation> {
        let (session, rest) = raw.split_once(':')?;
        let (window, pane) = rest.split_once('.')?;
        let is_id = |id: &str, sigil: char| {
            id.strip_prefix(sigil)
                .is_some_and(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()))
        };
        if session.is_empty() || session.contains('.') || !is_id(window, '@') || !is_id(pane, '%') {
            return None;
        }
        Some(TmuxLocation {
            session: session.to_string(),
            window: window.to_string(),
            pane: pane.to_string(),
        })
    }
}

/// One `<pid>.json` file. Everything but the pid is optional.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RegistryEntry {
    /// The pid from the file name; Claude Code names the file after its own pid.
    pub pid: u32,
    /// The `pid` field when it disagrees with the file name. Such an entry is inconsistent,
    /// and [`is_alive`] answers [`Liveness::Unknown`] for it.
    pub conflicting_pid: Option<u32>,
    /// `procStart` as written (`ps -o lstart` text in UTC); see [`StartTime::parse_lstart`].
    pub proc_start: Option<String>,
    pub session_id: Option<String>,
    pub cwd: Option<String>,
    pub kind: Kind,
    /// `status` as written: `busy`, `idle` or anything newer.
    pub status: Option<String>,
    /// `statusUpdatedAt`, milliseconds since the Unix epoch.
    pub status_updated_at: Option<u64>,
    pub name: Option<String>,
    /// `tmux`, absent outside tmux or when it does not parse.
    pub tmux: Option<TmuxLocation>,
    pub job_id: Option<String>,
    /// `updatedAt`, milliseconds since the Unix epoch.
    pub updated_at: Option<u64>,
}

impl RegistryEntry {
    /// Builds an entry from the file contents; `None` when they are not a JSON object.
    fn parse(file_pid: u32, bytes: &[u8]) -> Option<RegistryEntry> {
        let map: Map<String, Value> = serde_json::from_slice(bytes).ok()?;
        let text = |key: &str| map.get(key).and_then(Value::as_str).map(str::to_string);
        let millis = |key: &str| map.get(key).and_then(Value::as_u64);
        let field_pid = map
            .get("pid")
            .and_then(Value::as_u64)
            .and_then(|p| u32::try_from(p).ok());
        Some(RegistryEntry {
            pid: file_pid,
            conflicting_pid: field_pid.filter(|&p| p != file_pid),
            proc_start: text("procStart"),
            session_id: text("sessionId"),
            cwd: text("cwd"),
            kind: Kind::parse(map.get("kind").and_then(Value::as_str)),
            status: text("status"),
            status_updated_at: millis("statusUpdatedAt"),
            name: text("name"),
            tmux: map
                .get("tmux")
                .and_then(Value::as_str)
                .and_then(TmuxLocation::parse),
            job_id: text("jobId"),
            updated_at: millis("updatedAt"),
        })
    }
}

/// The pid in a file name of exactly `<digits>.json`, or `None` for any other name.
fn pid_from_name(name: &OsStr) -> Option<u32> {
    let digits = name.to_str()?.strip_suffix(".json")?;
    if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    digits.parse().ok().filter(|&pid| pid != 0)
}

/// Reads a registry file, refusing anything that is not a small regular file (a folder,
/// a FIFO that would block, something huge).
fn read_small_file(path: &Path) -> io::Result<Vec<u8>> {
    let meta = fs::metadata(path)?;
    if !meta.is_file() || meta.len() > MAX_FILE_BYTES {
        return Err(io::Error::other("not a registry file"));
    }
    fs::read(path)
}

/// Reads every `<pid>.json` in `dir`, sorted by pid. A missing or unreadable folder gives
/// an empty list; files that cannot be read or parsed are skipped.
pub fn read_dir(dir: &Path) -> Vec<RegistryEntry> {
    read_dir_with(dir, read_small_file)
}

/// [`read_dir`] with the file opener passed in, so tests can see which files were opened.
/// The opener is only ever called for names that passed [`pid_from_name`].
fn read_dir_with(
    dir: &Path,
    mut open: impl FnMut(&Path) -> io::Result<Vec<u8>>,
) -> Vec<RegistryEntry> {
    let Ok(listing) = fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut entries: Vec<RegistryEntry> = listing
        .flatten()
        .filter_map(|item| {
            let pid = pid_from_name(&item.file_name())?;
            let bytes = open(&item.path()).ok()?;
            RegistryEntry::parse(pid, &bytes)
        })
        .collect();
    entries.sort_by_key(|e| e.pid);
    entries
}

/// A process start time in whole seconds since the Unix epoch.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StartTime(pub i64);

impl StartTime {
    /// Parses `ps -o lstart` output in the C locale and UTC, e.g. `Thu Nov  2 07:05:09 2023`.
    /// Extra whitespace is allowed; anything else gives `None`.
    pub fn parse_lstart(raw: &str) -> Option<StartTime> {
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
        let days = days_from_civil(year, month, day);
        Some(StartTime(days * 86_400 + h * 3_600 + m * 60 + s))
    }

    /// Whether two readings describe the same process start.
    pub fn matches(self, other: StartTime) -> bool {
        (self.0 - other.0).abs() <= START_TOLERANCE_SECS
    }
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

/// What the process table says about one pid.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProcessStart {
    /// No process has this pid.
    Missing,
    /// A process with this pid started at this time.
    At(StartTime),
    /// The question could not be answered (the tool failed or printed something unexpected).
    Unknown,
}

/// Looks up processes by pid.
pub trait ProcessTable {
    fn start_time(&self, pid: u32) -> ProcessStart;
}

/// The real process table, read with `/bin/ps -o lstart= -p <pid>` under `LC_ALL=C` and
/// `TZ=UTC`, the same text Claude Code stores in `procStart`.
#[derive(Debug, Clone, Copy, Default)]
pub struct SystemProcesses;

impl ProcessTable for SystemProcesses {
    fn start_time(&self, pid: u32) -> ProcessStart {
        run_ps("/bin/ps", pid)
    }
}

/// Runs `program` as `ps` for one pid.
fn run_ps(program: &str, pid: u32) -> ProcessStart {
    if pid == 0 {
        return ProcessStart::Missing;
    }
    let output = Command::new(program)
        .args(["-o", "lstart=", "-p", &pid.to_string()])
        .env("LC_ALL", "C")
        .env("TZ", "UTC")
        .stdin(Stdio::null())
        .output();
    match output {
        Ok(out) => ps_result(out.status.code(), &String::from_utf8_lossy(&out.stdout)),
        Err(_) => ProcessStart::Unknown,
    }
}

/// Interprets `ps`: exit 1 with no output means no such process.
fn ps_result(code: Option<i32>, stdout: &str) -> ProcessStart {
    match code {
        Some(0) => StartTime::parse_lstart(stdout).map_or(ProcessStart::Unknown, ProcessStart::At),
        Some(1) if stdout.trim().is_empty() => ProcessStart::Missing,
        _ => ProcessStart::Unknown,
    }
}

/// Whether the process behind an entry is still running.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Liveness {
    /// The pid exists and started when the entry says.
    Alive,
    /// No such pid, or the pid now belongs to a process that started at another time.
    Dead,
    /// Cannot tell: the pid exists but the entry has no usable `procStart`, the entry's
    /// pids disagree, the start times differ by what looks like a time zone shift, or the
    /// process table could not be read. Never treat as either.
    Unknown,
}

/// Checks one entry against the process table.
pub fn is_alive(entry: &RegistryEntry, procs: &impl ProcessTable) -> Liveness {
    if entry.conflicting_pid.is_some() {
        return Liveness::Unknown;
    }
    let actual = match procs.start_time(entry.pid) {
        ProcessStart::Missing => return Liveness::Dead,
        ProcessStart::Unknown => return Liveness::Unknown,
        ProcessStart::At(actual) => actual,
    };
    match entry
        .proc_start
        .as_deref()
        .and_then(StartTime::parse_lstart)
    {
        None => Liveness::Unknown,
        Some(expected) if expected.matches(actual) => Liveness::Alive,
        Some(expected) if looks_like_zone_shift(expected, actual) => Liveness::Unknown,
        Some(_) => Liveness::Dead,
    }
}

/// Time zone offsets are whole multiples of this.
const ZONE_STEP_SECS: i64 = 15 * 60;

/// The largest time zone offset handled (UTC+14).
const ZONE_MAX_SECS: i64 = 14 * 3_600;

/// Whether two start times differ by a non-zero whole multiple of 15 minutes, up to 14 hours
/// (within [`START_TOLERANCE_SECS`]): the mark of a `procStart` written in another time zone
/// format, not of a reused pid.
fn looks_like_zone_shift(expected: StartTime, actual: StartTime) -> bool {
    let diff = (expected.0 - actual.0).abs();
    let off_step = diff % ZONE_STEP_SECS;
    let near_step =
        off_step <= START_TOLERANCE_SECS || ZONE_STEP_SECS - off_step <= START_TOLERANCE_SECS;
    diff > START_TOLERANCE_SECS && diff <= ZONE_MAX_SECS + START_TOLERANCE_SECS && near_step
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;
    use std::collections::HashMap;
    use std::path::PathBuf;

    fn fixtures() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/registry")
    }

    fn entry(entries: &[RegistryEntry], pid: u32) -> &RegistryEntry {
        entries
            .iter()
            .find(|e| e.pid == pid)
            .expect("entry present")
    }

    /// A fresh, empty temporary folder unique to this test process and `tag`.
    fn temp_dir(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("pult-registry-{}-{tag}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn reads_only_pid_json_files_sorted() {
        let entries = read_dir(&fixtures());
        let pids: Vec<u32> = entries.iter().map(|e| e.pid).collect();
        // 4245 is cut short and 4246 is a JSON array: both skipped.
        assert_eq!(pids, [4242, 4243, 4244, 4247]);
        for e in &entries {
            let id = e.session_id.as_deref().unwrap_or_default();
            assert!(
                !id.contains("WAS-READ"),
                "a non-registry file was read: {id}"
            );
        }
    }

    #[test]
    fn parses_an_interactive_tmux_entry() {
        let entries = read_dir(&fixtures());
        let e = entry(&entries, 4242);
        assert_eq!(e.conflicting_pid, None);
        assert_eq!(e.proc_start.as_deref(), Some("Tue Nov 14 22:13:20 2023"));
        assert_eq!(
            e.session_id.as_deref(),
            Some("00000000-0000-4000-8000-000000004242")
        );
        assert_eq!(e.cwd.as_deref(), Some("/tmp/example-project"));
        assert_eq!(e.kind, Kind::Interactive);
        assert_eq!(e.status.as_deref(), Some("idle"));
        assert_eq!(e.status_updated_at, Some(1_700_000_400_000));
        assert_eq!(e.updated_at, Some(1_700_000_500_000));
        assert_eq!(e.name.as_deref(), Some("example-project"));
        assert_eq!(e.job_id, None);
        assert_eq!(
            e.tmux,
            Some(TmuxLocation {
                session: "work".into(),
                window: "@3".into(),
                pane: "%7".into(),
            })
        );
    }

    #[test]
    fn parses_a_background_job_entry() {
        let entries = read_dir(&fixtures());
        let e = entry(&entries, 4243);
        assert_eq!(e.kind, Kind::Background);
        assert_eq!(e.status.as_deref(), Some("busy"));
        assert_eq!(e.job_id.as_deref(), Some("a1b2c3d4"));
        assert_eq!(e.tmux, None);
        assert_eq!(
            StartTime::parse_lstart(e.proc_start.as_deref().unwrap()),
            Some(StartTime(1_698_908_709))
        );
    }

    #[test]
    fn unknown_values_and_wrong_types_read_as_absent() {
        let entries = read_dir(&fixtures());
        let e = entry(&entries, 4244);
        assert_eq!(e.kind, Kind::Unknown("daemon".into()));
        assert_eq!(e.status.as_deref(), Some("thinking"));
        assert_eq!(e.tmux, None, "unparsable tmux location");
        assert_eq!(e.proc_start, None, "procStart of the wrong type");
        assert_eq!(e.updated_at, None);
        assert_eq!(e.name, None);
        assert_eq!(e.session_id, None);
        assert_eq!(
            e.conflicting_pid, None,
            "no pid field: the file name decides"
        );
    }

    #[test]
    fn missing_kind_is_unknown_empty() {
        let e = RegistryEntry::parse(1, b"{}").unwrap();
        assert_eq!(e.kind, Kind::Unknown(String::new()));
        assert_eq!(RegistryEntry::parse(1, b"\"text\""), None);
        assert_eq!(RegistryEntry::parse(1, b"not json"), None);
    }

    #[test]
    fn a_pid_field_that_disagrees_is_recorded() {
        let entries = read_dir(&fixtures());
        let e = entry(&entries, 4247);
        assert_eq!(e.conflicting_pid, Some(5000));
        let huge = RegistryEntry::parse(7, br#"{"pid": 99999999999}"#).unwrap();
        assert_eq!(
            huge.conflicting_pid, None,
            "an out-of-range pid field is ignored"
        );
        let same = RegistryEntry::parse(7, br#"{"pid": 7}"#).unwrap();
        assert_eq!(same.conflicting_pid, None);
    }

    #[test]
    fn opens_nothing_but_pid_json_files() {
        let opened = RefCell::new(Vec::new());
        let entries = read_dir_with(&fixtures(), |path| {
            let name = path.file_name().unwrap().to_string_lossy().into_owned();
            assert!(!name.ends_with(".key"), "tried to open a key file: {name}");
            opened.borrow_mut().push(name);
            read_small_file(path)
        });
        let mut opened = opened.into_inner();
        opened.sort();
        assert_eq!(
            opened,
            [
                "4242.json",
                "4243.json",
                "4244.json",
                "4245.json",
                "4246.json",
                "4247.json"
            ]
        );
        assert_eq!(entries.len(), 4);
    }

    #[test]
    fn file_names_are_matched_exactly() {
        let pid = |s: &str| pid_from_name(OsStr::new(s));
        assert_eq!(pid("4242.json"), Some(4242));
        assert_eq!(pid("4242.0123456789abcdef.key"), None);
        assert_eq!(pid("4242.key"), None);
        assert_eq!(pid("4242.json.bak"), None);
        assert_eq!(pid("+4242.json"), None);
        assert_eq!(pid("-1.json"), None);
        assert_eq!(pid(" 42.json"), None);
        assert_eq!(pid(".json"), None);
        assert_eq!(pid("notes.json"), None);
        assert_eq!(pid("0.json"), None);
        assert_eq!(pid("99999999999.json"), None, "does not fit a pid");
        assert_eq!(pid("4242.JSON"), None);
    }

    #[cfg(unix)]
    #[test]
    fn non_utf8_names_are_skipped() {
        use std::os::unix::ffi::OsStrExt;
        assert_eq!(pid_from_name(OsStr::from_bytes(b"42\xff.json")), None);
    }

    #[test]
    fn missing_folder_gives_nothing() {
        assert!(read_dir(&fixtures().join("no-such-folder")).is_empty());
    }

    #[test]
    fn folders_and_huge_files_named_like_entries_are_skipped() {
        let dir = temp_dir("odd");
        fs::create_dir(dir.join("4300.json")).unwrap();
        let huge = format!(
            r#"{{"pid": 4301, "name": "{}"}}"#,
            "x".repeat(MAX_FILE_BYTES as usize)
        );
        fs::write(dir.join("4301.json"), huge).unwrap();
        fs::write(dir.join("4302.json"), r#"{"pid": 4302}"#).unwrap();
        let pids: Vec<u32> = read_dir(&dir).iter().map(|e| e.pid).collect();
        fs::remove_dir_all(&dir).unwrap();
        assert_eq!(pids, [4302]);
    }

    #[test]
    fn tmux_locations() {
        let loc = TmuxLocation::parse("claude-1:@12.%345").unwrap();
        assert_eq!(
            (loc.session.as_str(), loc.window.as_str(), loc.pane.as_str()),
            ("claude-1", "@12", "%345")
        );
        for bad in [
            "",
            "work",
            "work:@3",
            "work:@3.",
            ":@3.%7",
            "work:3.%7",
            "work:@3.7",
            "work:@.%7",
            "work:@3.%",
            "work:@3.%7x",
            "a.b:@3.%7",
            "work:@3.%7.%8",
            "a:b:@3.%7",
        ] {
            assert_eq!(TmuxLocation::parse(bad), None, "{bad:?}");
        }
    }

    #[test]
    fn lstart_parsing() {
        let parse = StartTime::parse_lstart;
        assert_eq!(
            parse("Tue Nov 14 22:13:20 2023"),
            Some(StartTime(1_700_000_000))
        );
        assert_eq!(parse("Thu Jan  1 00:00:00 1970\n"), Some(StartTime(0)));
        assert_eq!(
            parse("  Thu Feb 29 12:00:00 2024    "),
            Some(StartTime(1_709_208_000))
        );
        assert_eq!(
            parse("Sat Mar  1 00:00:00 2000"),
            Some(StartTime(951_868_800))
        );
        for bad in [
            "",
            "Tue Nov 14 22:13:20",
            "Tue Nov 14 22:13:20 2023 extra",
            "Tue Foo 14 22:13:20 2023",
            "Tue Nov 0 22:13:20 2023",
            "Tue Nov 32 22:13:20 2023",
            "Tue Nov xx 22:13:20 2023",
            "Tue Nov 14 22:13:20 1969",
            "Tue Nov 14 22:13:20 year",
            "Tue Nov 14 22:13 2023",
            "Tue Nov 14 22:13:20:01 2023",
            "Tue Nov 14 22:xx:20 2023",
            "Tue Nov 14 24:00:00 2023",
            "Tue Nov 14 23:60:00 2023",
            "Tue Nov 14 23:59:61 2023",
            "1700000000",
        ] {
            assert_eq!(parse(bad), None, "{bad:?}");
        }
    }

    #[test]
    fn start_times_match_within_tolerance() {
        let t = StartTime(1_000);
        assert!(t.matches(StartTime(1_000)));
        assert!(t.matches(StartTime(1_001)));
        assert!(t.matches(StartTime(999)));
        assert!(!t.matches(StartTime(1_002)));
        assert!(!t.matches(StartTime(998)));
    }

    /// A process table with fixed answers; pids not listed are missing.
    struct FakeProcesses(HashMap<u32, ProcessStart>);

    impl ProcessTable for FakeProcesses {
        fn start_time(&self, pid: u32) -> ProcessStart {
            self.0.get(&pid).copied().unwrap_or(ProcessStart::Missing)
        }
    }

    fn with_entry(proc_start: Option<&str>) -> RegistryEntry {
        let mut e = RegistryEntry::parse(4242, b"{}").unwrap();
        e.proc_start = proc_start.map(str::to_string);
        e
    }

    fn table(pid: u32, start: ProcessStart) -> FakeProcesses {
        FakeProcesses(HashMap::from([(pid, start)]))
    }

    #[test]
    fn liveness() {
        const STARTED: &str = "Tue Nov 14 22:13:20 2023";
        let at = |secs| ProcessStart::At(StartTime(secs));
        let alive = with_entry(Some(STARTED));

        assert_eq!(
            is_alive(&alive, &table(4242, at(1_700_000_000))),
            Liveness::Alive
        );
        assert_eq!(
            is_alive(&alive, &table(4242, at(1_700_000_001))),
            Liveness::Alive
        );
        // The pid now belongs to a process started later: reused pid.
        assert_eq!(
            is_alive(&alive, &table(4242, at(1_700_086_400))),
            Liveness::Dead
        );
        // No such process.
        assert_eq!(is_alive(&alive, &table(1, at(0))), Liveness::Dead);
        // The process table could not be read.
        assert_eq!(
            is_alive(&alive, &table(4242, ProcessStart::Unknown)),
            Liveness::Unknown
        );
        // The pid exists but the entry has no usable procStart.
        let running = table(4242, at(1_700_000_000));
        assert_eq!(is_alive(&with_entry(None), &running), Liveness::Unknown);
        assert_eq!(
            is_alive(&with_entry(Some("soon")), &running),
            Liveness::Unknown
        );
        // No procStart and no process: nothing is running.
        assert_eq!(
            is_alive(&with_entry(None), &table(1, at(0))),
            Liveness::Dead
        );
    }

    #[test]
    fn a_time_zone_shift_is_unknown_not_dead() {
        const STARTED: &str = "Tue Nov 14 22:13:20 2023";
        const AT: i64 = 1_700_000_000;
        let entry = with_entry(Some(STARTED));
        let check = |offset: i64| {
            is_alive(
                &entry,
                &table(4242, ProcessStart::At(StartTime(AT + offset))),
            )
        };
        let unknown = [
            900,                  // +15 min
            -3_600,               // -1 h
            -(5 * 3_600 + 1_800), // -5 h 30 min
            5 * 3_600 + 2_700,    // +5 h 45 min
            3_600 - 1,            // 1 h within tolerance
            3_600 + 1,
            14 * 3_600,        // the largest offset
            -(14 * 3_600) - 1, // the largest offset within tolerance
        ];
        for offset in unknown {
            assert_eq!(check(offset), Liveness::Unknown, "offset {offset}");
        }
        let dead = [
            7 * 60,  // not a multiple of 15 min
            900 + 2, // outside the tolerance
            900 - 2,
            14 * 3_600 + 900,  // beyond 14 h
            24 * 3_600,        // a day later
            -(14 * 3_600) - 2, // beyond 14 h and the tolerance
        ];
        for offset in dead {
            assert_eq!(check(offset), Liveness::Dead, "offset {offset}");
        }
        // Still alive within the tolerance, and still dead when the pid is gone.
        assert_eq!(check(1), Liveness::Alive);
        assert_eq!(
            is_alive(&entry, &table(1, ProcessStart::At(StartTime(AT + 3_600)))),
            Liveness::Dead
        );
    }

    #[test]
    fn conflicting_pids_are_unknown() {
        let entries = read_dir(&fixtures());
        let e = entry(&entries, 4247);
        let both = FakeProcesses(HashMap::from([
            (4247, ProcessStart::At(StartTime(1_700_000_000))),
            (5000, ProcessStart::At(StartTime(1_700_000_000))),
        ]));
        assert_eq!(is_alive(e, &both), Liveness::Unknown);
        assert_eq!(
            is_alive(e, &FakeProcesses(HashMap::new())),
            Liveness::Unknown
        );
    }

    #[test]
    fn ps_output_is_interpreted() {
        assert_eq!(
            ps_result(Some(0), "Tue Nov 14 22:13:20 2023    \n"),
            ProcessStart::At(StartTime(1_700_000_000))
        );
        assert_eq!(ps_result(Some(0), "garbage\n"), ProcessStart::Unknown);
        assert_eq!(ps_result(Some(1), ""), ProcessStart::Missing);
        assert_eq!(ps_result(Some(1), "something\n"), ProcessStart::Unknown);
        assert_eq!(ps_result(Some(2), ""), ProcessStart::Unknown);
        assert_eq!(ps_result(None, ""), ProcessStart::Unknown);
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn system_processes_sees_this_process() {
        let probe = SystemProcesses.start_time(std::process::id());
        let started = match probe {
            ProcessStart::At(t) => t.0,
            _ => i64::MIN,
        };
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_secs() as i64;
        // Started within the last day, and not in the future: the UTC reading is right.
        assert!(
            started <= now + 1 && started > now - 86_400,
            "probe {probe:?} vs now {now}"
        );
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn system_processes_reports_missing_pids() {
        // macOS pids stay below 100000, so these never exist.
        assert_eq!(SystemProcesses.start_time(u32::MAX), ProcessStart::Missing);
        assert_eq!(SystemProcesses.start_time(0), ProcessStart::Missing);
    }

    #[test]
    fn a_missing_ps_is_unknown() {
        assert_eq!(
            run_ps("/nonexistent/pult-test/ps", 4242),
            ProcessStart::Unknown
        );
    }
}
