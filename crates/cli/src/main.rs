//! The `pult` command.
//!
//! `pult list` prints every Claude Code session, one line each, or as JSON with `--json`.
//! It reads Claude Code's folders and writes only Pult's index cache.

use std::io::{self, Write};
use std::path::PathBuf;
use std::process::ExitCode;

use pult_core::model::{Place, Session, Status};
use pult_core::registry::{ProcessTable, SystemProcesses};
use pult_core::snapshot::{Paths, Snapshotter};
use pult_core::tmux::{self, Tmux};

/// What the user asked for on the command line.
#[derive(Debug, PartialEq, Eq)]
enum Command {
    Help,
    Version,
    /// Print the session list, as JSON when `json` is set.
    List {
        json: bool,
    },
}

/// A command line that could not be understood.
#[derive(Debug, PartialEq, Eq)]
enum ArgError {
    Unknown(String),
    TooMany,
}

impl std::fmt::Display for ArgError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ArgError::Unknown(arg) => write!(f, "unknown argument '{arg}'"),
            ArgError::TooMany => write!(f, "too many arguments"),
        }
    }
}

/// Parses the arguments that follow the program name.
fn parse_args(args: &[String]) -> Result<Command, ArgError> {
    match args {
        [] => Ok(Command::Help),
        [first, rest @ ..] if first == "list" => match rest {
            [] => Ok(Command::List { json: false }),
            [flag] if flag == "--json" => Ok(Command::List { json: true }),
            [other] => Err(ArgError::Unknown(other.to_string())),
            _ => Err(ArgError::TooMany),
        },
        [arg] => match arg.as_str() {
            "-h" | "--help" | "help" => Ok(Command::Help),
            "-V" | "--version" | "version" => Ok(Command::Version),
            other => Err(ArgError::Unknown(other.to_string())),
        },
        _ => Err(ArgError::TooMany),
    }
}

fn help_text() -> String {
    format!(
        "pult {version}\n\
         Control panel for Claude Code sessions.\n\
         \n\
         Usage: pult [OPTION]\n       \
         pult list [--json]\n\
         \n\
         Commands:\n  \
         list           Print every session: status, place, project, title, last activity\n  \
         list --json    Print the sessions as JSON\n\
         \n\
         Options:\n  \
         -h, --help     Print this help\n  \
         -V, --version  Print the version\n",
        version = pult_core::version()
    )
}

/// What `run` needs from the outside world; `main` fills it from the real environment.
struct Context<P: ProcessTable> {
    /// The home folder; `None` when `$HOME` is not set.
    home: Option<PathBuf>,
    /// `None` when tmux is not installed.
    tmux: Option<Tmux>,
    procs: P,
}

/// Longest title printed by `pult list`, in characters.
const TITLE_WIDTH: usize = 60;

/// The text cut to `width` characters, with `…` marking a cut.
fn cut(text: &str, width: usize) -> String {
    if text.chars().count() <= width {
        return text.to_string();
    }
    let mut out: String = text.chars().take(width - 1).collect();
    out.push('…');
    out
}

fn status_name(status: Status) -> &'static str {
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
fn place_tag(place: Option<Place>) -> &'static str {
    match place {
        None => "-",
        Some(Place::Pult) => "pult",
        Some(Place::External) => "external",
        Some(Place::Terminal) => "terminal",
        Some(Place::Background) => "background",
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

/// One line of `pult list`.
fn list_line(s: &Session) -> String {
    format!(
        "{:<11}  {:<10}  {}  {}  {}",
        status_name(s.status),
        place_tag(s.place),
        s.project,
        cut(&s.title, TITLE_WIDTH),
        iso_time(s.since)
    )
}

fn write_list(sessions: &[Session], json: bool, out: &mut dyn Write) -> io::Result<()> {
    if json {
        serde_json::to_writer(&mut *out, sessions)?;
        writeln!(out)
    } else {
        sessions
            .iter()
            .try_for_each(|s| writeln!(out, "{}", list_line(s)))
    }
}

/// Runs the command line and returns the process exit code.
fn run<P: ProcessTable>(
    args: &[String],
    ctx: &Context<P>,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> ExitCode {
    let written = match parse_args(args) {
        Ok(Command::Help) => out.write_all(help_text().as_bytes()),
        Ok(Command::Version) => writeln!(out, "pult {}", pult_core::version()),
        Ok(Command::List { json }) => {
            let Some(home) = &ctx.home else {
                let _ = writeln!(err, "pult: HOME is not set");
                return ExitCode::FAILURE;
            };
            let mut snap = Snapshotter::new(Paths::from_home(home), ctx.tmux.clone());
            write_list(&snap.snapshot(&ctx.procs), json, out)
        }
        Err(e) => {
            // If stderr is gone there is nobody to tell.
            let _ = writeln!(err, "pult: {e}\nTry 'pult --help'.");
            return ExitCode::from(2);
        }
    };
    match written {
        Ok(()) => ExitCode::SUCCESS,
        Err(_) => ExitCode::FAILURE,
    }
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let ctx = Context {
        home: std::env::var_os("HOME")
            .filter(|h| !h.is_empty())
            .map(PathBuf::from),
        tmux: tmux::locate(std::env::var_os("PATH").as_deref()).map(Tmux::new),
        procs: SystemProcesses,
    };
    run(
        &args,
        &ctx,
        &mut io::stdout().lock(),
        &mut io::stderr().lock(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use pult_core::registry::{ProcessStart, StartTime};
    use std::fs;
    use std::path::Path;
    use std::sync::atomic::{AtomicUsize, Ordering};

    const BASIC: &str = include_str!("../../core/tests/fixtures/transcripts/basic.jsonl");
    const JOB: &str = include_str!("../../core/tests/fixtures/registry/4243.json");
    const JOB_ID: &str = "00000000-0000-4000-8000-000000004243";
    const BASIC_ID: &str = "0b7e4a52-1c3d-4e8f-9a6b-2d5c7e9f1a30";

    static COUNTER: AtomicUsize = AtomicUsize::new(0);

    /// A fake home folder under the system temp folder, removed when dropped.
    struct Home(PathBuf);

    impl Home {
        fn empty() -> Self {
            let n = COUNTER.fetch_add(1, Ordering::SeqCst);
            let dir = std::env::temp_dir().join(format!("pult-cli-{}-{n}", std::process::id()));
            let _ = fs::remove_dir_all(&dir);
            fs::create_dir_all(&dir).unwrap();
            Home(dir)
        }

        /// One history file and one running background job.
        fn with_sessions() -> Self {
            let home = Home::empty();
            let project = home.0.join(".claude/projects/-home-dev-acme-api");
            fs::create_dir_all(&project).unwrap();
            fs::write(project.join(format!("{BASIC_ID}.jsonl")), BASIC).unwrap();
            let registry = home.0.join(".claude/sessions");
            fs::create_dir_all(&registry).unwrap();
            fs::write(registry.join("4243.json"), JOB).unwrap();
            home
        }

        fn path(&self) -> &Path {
            &self.0
        }
    }

    impl Drop for Home {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    /// Only the fixture's background job (pid 4243) is running.
    struct FakeProcesses;

    impl ProcessTable for FakeProcesses {
        fn start_time(&self, pid: u32) -> ProcessStart {
            match pid {
                4243 => {
                    ProcessStart::At(StartTime::parse_lstart("Thu Nov  2 07:05:09 2023").unwrap())
                }
                _ => ProcessStart::Missing,
            }
        }
    }

    fn ctx(home: Option<&Path>) -> Context<FakeProcesses> {
        Context {
            home: home.map(Path::to_path_buf),
            tmux: None,
            procs: FakeProcesses,
        }
    }

    fn args(list: &[&str]) -> Vec<String> {
        list.iter().map(|s| s.to_string()).collect()
    }

    fn run_in(home: Option<&Path>, list: &[&str]) -> (ExitCode, String, String) {
        let (mut out, mut err) = (Vec::new(), Vec::new());
        let code = run(&args(list), &ctx(home), &mut out, &mut err);
        (
            code,
            String::from_utf8(out).unwrap(),
            String::from_utf8(err).unwrap(),
        )
    }

    fn run_captured(list: &[&str]) -> (ExitCode, String, String) {
        run_in(None, list)
    }

    /// A writer that always fails, like a closed pipe.
    struct Broken;

    impl Write for Broken {
        fn write(&mut self, _: &[u8]) -> io::Result<usize> {
            Err(io::Error::from(io::ErrorKind::BrokenPipe))
        }
        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }

    #[test]
    fn no_arguments_means_help() {
        assert_eq!(parse_args(&[]), Ok(Command::Help));
    }

    #[test]
    fn help_flags() {
        for flag in ["-h", "--help", "help"] {
            assert_eq!(parse_args(&args(&[flag])), Ok(Command::Help), "{flag}");
        }
    }

    #[test]
    fn version_flags() {
        for flag in ["-V", "--version", "version"] {
            assert_eq!(parse_args(&args(&[flag])), Ok(Command::Version), "{flag}");
        }
    }

    #[test]
    fn list_and_its_flag() {
        assert_eq!(
            parse_args(&args(&["list"])),
            Ok(Command::List { json: false })
        );
        assert_eq!(
            parse_args(&args(&["list", "--json"])),
            Ok(Command::List { json: true })
        );
    }

    #[test]
    fn bad_list_arguments() {
        assert_eq!(
            parse_args(&args(&["list", "--yaml"])),
            Err(ArgError::Unknown("--yaml".into()))
        );
        assert_eq!(
            parse_args(&args(&["list", "--json", "--json"])),
            Err(ArgError::TooMany)
        );
        assert_eq!(
            parse_args(&args(&["--json", "list"])),
            Err(ArgError::TooMany)
        );
        assert_eq!(
            parse_args(&args(&["--json"])),
            Err(ArgError::Unknown("--json".into()))
        );
    }

    #[test]
    fn unknown_argument_is_an_error() {
        assert_eq!(
            parse_args(&args(&["--frobnicate"])),
            Err(ArgError::Unknown("--frobnicate".into()))
        );
    }

    #[test]
    fn more_than_one_argument_is_an_error() {
        assert_eq!(
            parse_args(&args(&["--help", "--version"])),
            Err(ArgError::TooMany)
        );
    }

    #[test]
    fn error_messages() {
        assert_eq!(
            ArgError::Unknown("x".into()).to_string(),
            "unknown argument 'x'"
        );
        assert_eq!(ArgError::TooMany.to_string(), "too many arguments");
    }

    #[test]
    fn version_prints_name_and_version() {
        let (code, out, err) = run_captured(&["--version"]);
        assert_eq!(code, ExitCode::SUCCESS);
        assert_eq!(out, format!("pult {}\n", pult_core::version()));
        assert!(err.is_empty());
    }

    #[test]
    fn help_lists_the_commands_and_options() {
        let (code, out, err) = run_captured(&["--help"]);
        assert_eq!(code, ExitCode::SUCCESS);
        assert!(out.starts_with(&format!("pult {}\n", pult_core::version())));
        assert!(out.contains("Usage: pult [OPTION]"));
        assert!(out.contains("pult list [--json]"));
        assert!(out.contains("list --json"));
        assert!(out.contains("-h, --help"));
        assert!(out.contains("-V, --version"));
        assert!(err.is_empty());
    }

    #[test]
    fn list_prints_one_line_per_session() {
        let home = Home::with_sessions();
        let (code, out, err) = run_in(Some(home.path()), &["list"]);
        assert_eq!(code, ExitCode::SUCCESS, "{err}");
        let lines: Vec<&str> = out.lines().collect();
        assert_eq!(lines.len(), 2, "{out}");
        let job = lines
            .iter()
            .find(|l| l.contains("nightly-job"))
            .expect("job line");
        assert!(job.starts_with("working      background  "), "{job}");
        assert!(job.ends_with("2023-11-14T22:23:20Z"), "{job}");
        let history = lines.iter().find(|l| **l != *job).unwrap();
        assert!(
            history.starts_with("not_running  -           "),
            "{history}"
        );
        assert!(history.contains("acme-api"), "{history}");
        // The cache is the only thing written.
        assert!(home.path().join(".pult/cache/index.json").is_file());
    }

    #[test]
    fn list_json_prints_the_sessions() {
        let home = Home::with_sessions();
        let (code, out, err) = run_in(Some(home.path()), &["list", "--json"]);
        assert_eq!(code, ExitCode::SUCCESS, "{err}");
        assert!(out.ends_with("]\n"));
        let sessions: Vec<Session> = serde_json::from_str(&out).unwrap();
        assert_eq!(sessions.len(), 2);
        let job = sessions.iter().find(|s| s.id == JOB_ID).unwrap();
        assert_eq!(job.status, Status::Working);
        assert_eq!(job.place, Some(Place::Background));
        assert!(sessions.iter().any(|s| s.id == BASIC_ID));
    }

    #[test]
    fn list_of_an_empty_home() {
        let home = Home::empty();
        assert_eq!(
            run_in(Some(home.path()), &["list"]),
            (ExitCode::SUCCESS, String::new(), String::new())
        );
        assert_eq!(
            run_in(Some(home.path()), &["list", "--json"]),
            (ExitCode::SUCCESS, "[]\n".to_string(), String::new())
        );
    }

    #[test]
    fn list_without_home_fails() {
        let (code, out, err) = run_in(None, &["list"]);
        assert_eq!(code, ExitCode::FAILURE);
        assert!(out.is_empty());
        assert_eq!(err, "pult: HOME is not set\n");
    }

    #[test]
    fn list_write_failure_is_reported_in_the_exit_code() {
        let home = Home::with_sessions();
        let mut err = Vec::new();
        for list in [&["list"][..], &["list", "--json"][..]] {
            assert_eq!(
                run(&args(list), &ctx(Some(home.path())), &mut Broken, &mut err),
                ExitCode::FAILURE
            );
        }
    }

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
    fn bad_arguments_exit_with_2_and_explain_on_stderr() {
        let (code, out, err) = run_captured(&["--nope"]);
        assert_eq!(code, ExitCode::from(2));
        assert!(out.is_empty());
        assert_eq!(err, "pult: unknown argument '--nope'\nTry 'pult --help'.\n");
        let (code, _, err) = run_captured(&["list", "--nope"]);
        assert_eq!(code, ExitCode::from(2));
        assert_eq!(err, "pult: unknown argument '--nope'\nTry 'pult --help'.\n");
    }

    #[test]
    fn write_failure_is_reported_in_the_exit_code() {
        let mut err = Vec::new();
        assert_eq!(
            run(&args(&["--version"]), &ctx(None), &mut Broken, &mut err),
            ExitCode::FAILURE
        );
        assert_eq!(
            run(&args(&["--help"]), &ctx(None), &mut Broken, &mut err),
            ExitCode::FAILURE
        );
        assert!(err.is_empty());
    }

    #[test]
    fn broken_stderr_still_exits_with_2() {
        let mut out = Vec::new();
        assert_eq!(
            run(&args(&["--nope"]), &ctx(None), &mut out, &mut Broken),
            ExitCode::from(2)
        );
        let mut broken = Broken;
        assert!(broken.flush().is_ok());
    }
}
