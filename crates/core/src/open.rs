//! The "may I open / start it" decision: what a click on a session row does. Pure, no I/O.
//!
//! Safety rule: there must never be two `claude` processes for one conversation. So the
//! decision never guesses towards starting: [`OpenAction::Start`] is returned only when every
//! source agrees that nothing runs the conversation (liveness not running, no pids, no
//! conflict, status not running, no place, kind or tmux session) and the id and folder are
//! plain. A live session is attached to (in tmux) or left alone (elsewhere); anything the
//! sources disagree on, or that cannot be read, is [`OpenAction::Unknown`] and does nothing.
//! Right before starting, the caller re-resolves the row and asks [`recheck`] again.

use std::path::{Path, PathBuf};

use serde::{Serialize, Serializer};

use crate::model::{Place, ProcessKind, Session, SessionLiveness, Status};
use crate::tmux::SessionName;

/// Longest session id accepted for `claude --resume`.
pub const MAX_ID_LEN: usize = 64;

/// Arguments of `claude` that resume or name an existing conversation; never allowed in
/// [`new_session_argv`].
const RESUME_FLAGS: [&str; 3] = ["resume", "continue", "session-id"];

/// Short-flag letters for resume (`-r`) and continue (`-c`).
const RESUME_SHORT: [char; 2] = ['r', 'c'];

/// What a click on a session does. The TS mirror will be `OpenAction` in the UI.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(
    tag = "action",
    rename_all = "snake_case",
    rename_all_fields = "camelCase"
)]
pub enum OpenAction {
    /// Live in a tmux pane: attach to that tmux session.
    Attach {
        #[serde(serialize_with = "serialize_name")]
        tmux_session: SessionName,
    },
    /// Live outside tmux: leave it alone and show a message.
    Elsewhere { reason: ElsewhereReason },
    /// No live process: start `claude --resume <id>` in a new owned tmux session in `cwd`.
    Start { session_id: String, cwd: PathBuf },
    /// The sources disagree or cannot be read: do nothing and show why.
    Unknown { why: String },
}

/// Why a live session cannot be opened here.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ElsewhereReason {
    /// A plain `claude` in another terminal.
    OtherTerminal,
    /// A background job; it must never be resumed.
    BackgroundJob,
}

impl ElsewhereReason {
    /// The text shown to the user.
    pub fn message(self) -> &'static str {
        match self {
            ElsewhereReason::OtherTerminal => {
                "Open in another terminal. Exit it there to open it here."
            }
            ElsewhereReason::BackgroundJob => {
                "Background job \u{2014} open it from claude (agents view)."
            }
        }
    }
}

impl OpenAction {
    /// The text shown to the user for [`OpenAction::Elsewhere`] and [`OpenAction::Unknown`];
    /// `None` for the actions that just happen.
    pub fn message(&self) -> Option<String> {
        match self {
            OpenAction::Elsewhere { reason } => Some(reason.message().to_string()),
            OpenAction::Unknown { why } => Some(format!(
                "Pult cannot tell whether this session is running: {why}"
            )),
            OpenAction::Attach { .. } | OpenAction::Start { .. } => None,
        }
    }
}

fn serialize_name<S: Serializer>(name: &SessionName, serializer: S) -> Result<S::Ok, S::Error> {
    serializer.serialize_str(name.as_str())
}

fn unknown(why: &str) -> OpenAction {
    OpenAction::Unknown {
        why: why.to_string(),
    }
}

fn elsewhere(reason: ElsewhereReason) -> OpenAction {
    OpenAction::Elsewhere { reason }
}

/// True for a plain session id: 1..=[`MAX_ID_LEN`] ASCII letters, digits and `-`, not
/// starting with `-` (so it can never be read as a flag).
pub fn is_valid_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= MAX_ID_LEN
        && !id.starts_with('-')
        && id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')
}

/// Decides what a click on `session` does. See the module doc for the safety rule.
pub fn open_action(session: &Session) -> OpenAction {
    if session.conflict {
        return unknown("more than one process claims this conversation.");
    }
    match session.liveness {
        SessionLiveness::Unknown => unknown("its process could not be confirmed."),
        SessionLiveness::Alive => alive_action(session),
        SessionLiveness::NotRunning => start_action(session),
    }
}

/// A confirmed live process: attach in tmux, otherwise leave it alone.
fn alive_action(session: &Session) -> OpenAction {
    if session.pids.is_empty() || session.status == Status::NotRunning {
        return unknown("it is reported live, but no running process is recorded.");
    }
    match (session.place, session.kind) {
        (Some(Place::Pult | Place::External), _) => attach_action(session.tmux_session.as_deref()),
        (Some(Place::Background), _) | (_, Some(ProcessKind::Background)) => {
            elsewhere(ElsewhereReason::BackgroundJob)
        }
        (Some(Place::Terminal), _) => elsewhere(ElsewhereReason::OtherTerminal),
        (None, _) => unknown("where its process runs is not confirmed."),
    }
}

fn attach_action(tmux_session: Option<&str>) -> OpenAction {
    match tmux_session.map(SessionName::new) {
        Some(Ok(tmux_session)) => OpenAction::Attach { tmux_session },
        Some(Err(_)) => unknown("its tmux session name is not safe to use."),
        None => unknown("its tmux session is not known."),
    }
}

/// No process claims it: start only when nothing else says otherwise.
fn start_action(session: &Session) -> OpenAction {
    let recorded = !session.pids.is_empty()
        || session.status != Status::NotRunning
        || session.place.is_some()
        || session.kind.is_some()
        || session.tmux_session.is_some();
    if recorded {
        return unknown("it is reported not running, but a process is recorded for it.");
    }
    let Some(cwd) = session
        .cwd
        .as_deref()
        .filter(|c| Path::new(c).is_absolute())
    else {
        return unknown("its project folder is not known.");
    };
    if !is_valid_id(&session.id) {
        return unknown("its session id is not a plain id.");
    }
    OpenAction::Start {
        session_id: session.id.clone(),
        cwd: PathBuf::from(cwd),
    }
}

/// Re-checks a decision right before acting on it, with the freshly re-resolved row for the
/// same id (`None` if it vanished). `Start` survives only if `before` was `Start` and the
/// fresh row still yields `Start` with the same id; otherwise the fresh row's answer wins.
pub fn recheck(before: &OpenAction, fresh: Option<&Session>) -> OpenAction {
    let Some(fresh) = fresh else {
        return unknown("the session is no longer listed.");
    };
    let now = open_action(fresh);
    match (&now, before) {
        (
            OpenAction::Start { session_id, .. },
            OpenAction::Start {
                session_id: was, ..
            },
        ) if session_id == was => now,
        (OpenAction::Start { .. }, _) => unknown("the session changed since it was clicked."),
        _ => now,
    }
}

/// The argument vector that resumes a conversation: `claude --resume <id>`. `None` when the
/// id is not a plain id ([`is_valid_id`]).
pub fn start_argv(session_id: &str) -> Option<Vec<String>> {
    is_valid_id(session_id).then(|| {
        ["claude", "--resume", session_id]
            .map(String::from)
            .to_vec()
    })
}

/// The argument vector of a new conversation: `claude` plus `extra`. `None` when `extra`
/// would resume or continue an existing conversation (`--resume`, `--continue`,
/// `--session-id`, `-r`, `-c`, also as `--flag=value` or in a short-flag cluster).
pub fn new_session_argv(extra: &[String]) -> Option<Vec<String>> {
    if extra.iter().any(|arg| is_resume_flag(arg)) {
        return None;
    }
    let mut argv = vec!["claude".to_string()];
    argv.extend(extra.iter().cloned());
    Some(argv)
}

fn is_resume_flag(arg: &str) -> bool {
    if let Some(long) = arg.strip_prefix("--") {
        let name = long.split_once('=').map_or(long, |(name, _)| name);
        return RESUME_FLAGS.contains(&name);
    }
    arg.strip_prefix('-')
        .is_some_and(|short| short.chars().any(|c| RESUME_SHORT.contains(&c)))
}

#[cfg(test)]
mod tests {
    use super::*;

    const ID: &str = "0b5e6c1a-7d2f-4e88-9a10-3c4d5e6f7a8b";
    const CWD: &str = "/home/dev/acme-api";

    fn not_running() -> Session {
        Session {
            id: ID.to_string(),
            title: "Fix the login bug".to_string(),
            project: "acme-api".to_string(),
            cwd: Some(CWD.to_string()),
            branch: Some("main".to_string()),
            status: Status::NotRunning,
            since: 1_700_000_000_000,
            place: None,
            doing: None,
            error: None,
            liveness: SessionLiveness::NotRunning,
            conflict: false,
            pids: vec![],
            tmux_session: None,
            kind: None,
        }
    }

    fn alive(place: Place, tmux_session: Option<&str>) -> Session {
        Session {
            status: Status::Idle,
            place: Some(place),
            liveness: SessionLiveness::Alive,
            pids: vec![4242],
            tmux_session: tmux_session.map(String::from),
            kind: Some(ProcessKind::Interactive),
            ..not_running()
        }
    }

    fn start() -> OpenAction {
        OpenAction::Start {
            session_id: ID.to_string(),
            cwd: PathBuf::from(CWD),
        }
    }

    fn name(text: &str) -> SessionName {
        SessionName::new(text).unwrap()
    }

    fn is_unknown(action: &OpenAction) -> bool {
        matches!(action, OpenAction::Unknown { .. })
    }

    // One test per row of the decision table, in its order.

    #[test]
    fn a_conflict_is_unknown_even_when_everything_else_says_start() {
        let session = Session {
            conflict: true,
            ..not_running()
        };
        assert!(is_unknown(&open_action(&session)));
        let session = Session {
            conflict: true,
            pids: vec![4242, 4243],
            ..alive(Place::Pult, Some("pult-1"))
        };
        assert!(is_unknown(&open_action(&session)));
    }

    #[test]
    fn unknown_liveness_is_unknown() {
        let session = Session {
            liveness: SessionLiveness::Unknown,
            ..alive(Place::Pult, Some("pult-1"))
        };
        assert!(is_unknown(&open_action(&session)));
    }

    #[test]
    fn alive_in_tmux_attaches() {
        for (place, tmux) in [(Place::Pult, "pult-1"), (Place::External, "work")] {
            assert_eq!(
                open_action(&alive(place, Some(tmux))),
                OpenAction::Attach {
                    tmux_session: name(tmux)
                }
            );
        }
    }

    #[test]
    fn alive_in_tmux_without_a_safe_name_is_unknown() {
        for place in [Place::Pult, Place::External] {
            for tmux in [None, Some("bad name"), Some("-t"), Some("a:b"), Some("")] {
                let action = open_action(&alive(place, tmux));
                assert!(is_unknown(&action), "{place:?} {tmux:?}: {action:?}");
            }
        }
    }

    #[test]
    fn a_background_job_is_elsewhere() {
        let job = elsewhere(ElsewhereReason::BackgroundJob);
        assert_eq!(open_action(&alive(Place::Background, None)), job);
        let session = Session {
            kind: Some(ProcessKind::Background),
            ..alive(Place::Terminal, None)
        };
        assert_eq!(open_action(&session), job);
    }

    #[test]
    fn a_plain_terminal_is_elsewhere() {
        assert_eq!(
            open_action(&alive(Place::Terminal, None)),
            elsewhere(ElsewhereReason::OtherTerminal)
        );
    }

    #[test]
    fn alive_without_a_place_is_unknown() {
        let session = Session {
            place: None,
            ..alive(Place::Terminal, None)
        };
        assert!(is_unknown(&open_action(&session)));
    }

    #[test]
    fn not_running_with_a_folder_starts() {
        assert_eq!(open_action(&not_running()), start());
    }

    #[test]
    fn not_running_without_a_usable_folder_is_unknown() {
        for cwd in [None, Some(""), Some("acme-api")] {
            let session = Session {
                cwd: cwd.map(String::from),
                ..not_running()
            };
            assert!(is_unknown(&open_action(&session)), "{cwd:?}");
        }
    }

    #[test]
    fn disagreeing_sources_are_unknown() {
        let rows = [
            Session {
                status: Status::Working,
                ..not_running()
            },
            Session {
                pids: vec![4242],
                ..not_running()
            },
            Session {
                place: Some(Place::Terminal),
                ..not_running()
            },
            Session {
                kind: Some(ProcessKind::Interactive),
                ..not_running()
            },
            Session {
                tmux_session: Some("pult-1".to_string()),
                ..not_running()
            },
            Session {
                status: Status::NotRunning,
                ..alive(Place::Pult, Some("pult-1"))
            },
            Session {
                pids: vec![],
                ..alive(Place::Terminal, None)
            },
        ];
        for row in rows {
            assert!(is_unknown(&open_action(&row)), "{row:?}");
        }
    }

    #[test]
    fn not_running_with_an_unsafe_id_is_unknown() {
        let session = Session {
            id: "abc; rm -rf /".to_string(),
            ..not_running()
        };
        assert!(is_unknown(&open_action(&session)));
    }

    /// Every combination of the fields the decision reads. `Start` and `Attach` appear only
    /// for the exact combinations the safety rule allows.
    #[test]
    fn start_and_attach_appear_only_where_allowed() {
        let livenesses = [
            SessionLiveness::Alive,
            SessionLiveness::Unknown,
            SessionLiveness::NotRunning,
        ];
        let places = [
            None,
            Some(Place::Pult),
            Some(Place::External),
            Some(Place::Terminal),
            Some(Place::Background),
        ];
        let kinds = [
            None,
            Some(ProcessKind::Interactive),
            Some(ProcessKind::Background),
            Some(ProcessKind::Other),
        ];
        let pid_lists: [Vec<u32>; 2] = [vec![], vec![4242]];
        let cwds = [None, Some(CWD.to_string())];
        let tmux_names = [
            None,
            Some("pult-1".to_string()),
            Some("bad name".to_string()),
        ];
        let ids = [ID, "--resume"];
        let mut count = 0;
        for liveness in livenesses {
            for place in places {
                for kind in kinds {
                    for conflict in [false, true] {
                        for status in Status::ALL {
                            for pids in &pid_lists {
                                for cwd in &cwds {
                                    for tmux in &tmux_names {
                                        for id in ids {
                                            let session = Session {
                                                id: id.to_string(),
                                                liveness,
                                                place,
                                                kind,
                                                conflict,
                                                status,
                                                pids: pids.clone(),
                                                cwd: cwd.clone(),
                                                tmux_session: tmux.clone(),
                                                ..not_running()
                                            };
                                            check_invariant(&session);
                                            count += 1;
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
        assert_eq!(count, 3 * 5 * 4 * 2 * 6 * 2 * 2 * 3 * 2);
    }

    fn check_invariant(s: &Session) {
        let action = open_action(s);
        let may_start = s.liveness == SessionLiveness::NotRunning
            && s.pids.is_empty()
            && !s.conflict
            && s.status == Status::NotRunning
            && s.place.is_none()
            && s.kind.is_none()
            && s.tmux_session.is_none()
            && s.cwd.is_some()
            && is_valid_id(&s.id);
        let may_attach = s.liveness == SessionLiveness::Alive
            && !s.conflict
            && !s.pids.is_empty()
            && s.status != Status::NotRunning
            && matches!(s.place, Some(Place::Pult | Place::External))
            && s.tmux_session.as_deref() == Some("pult-1");
        match &action {
            OpenAction::Start { session_id, cwd } => {
                assert!(may_start, "{s:?}");
                assert_eq!(session_id, &s.id);
                assert_eq!(cwd.to_str(), s.cwd.as_deref());
            }
            OpenAction::Attach { tmux_session } => {
                assert!(may_attach, "{s:?}");
                assert_eq!(Some(tmux_session.as_str()), s.tmux_session.as_deref());
            }
            OpenAction::Elsewhere { .. } => {
                assert_eq!(s.liveness, SessionLiveness::Alive, "{s:?}");
                assert!(!s.conflict, "{s:?}");
            }
            OpenAction::Unknown { .. } => {}
        }
        assert_eq!(
            matches!(action, OpenAction::Start { .. }),
            may_start,
            "{s:?}"
        );
        assert_eq!(
            matches!(action, OpenAction::Attach { .. }),
            may_attach,
            "{s:?}"
        );
    }

    #[test]
    fn plain_ids_are_valid() {
        for id in [ID, "a", "ABC-123", &"x".repeat(MAX_ID_LEN)] {
            assert!(is_valid_id(id), "{id}");
        }
    }

    #[test]
    fn unsafe_ids_are_rejected() {
        let too_long = "x".repeat(MAX_ID_LEN + 1);
        for id in [
            "",
            "two words",
            " leading",
            "a;b",
            "a&&b",
            "$(id)",
            "../etc",
            "a_b",
            "a.b",
            "--resume",
            "--flag",
            "-r",
            "-",
            "line\nbreak",
            "caf\u{e9}",
            &too_long,
        ] {
            assert!(!is_valid_id(id), "{id:?}");
            assert_eq!(start_argv(id), None, "{id:?}");
        }
    }

    #[test]
    fn recheck_keeps_start_while_still_startable() {
        assert_eq!(recheck(&start(), Some(&not_running())), start());
    }

    #[test]
    fn recheck_follows_a_session_that_became_alive() {
        let fresh = alive(Place::Terminal, None);
        assert_eq!(
            recheck(&start(), Some(&fresh)),
            elsewhere(ElsewhereReason::OtherTerminal)
        );
        let fresh = alive(Place::Pult, Some("pult-2"));
        assert_eq!(
            recheck(&start(), Some(&fresh)),
            OpenAction::Attach {
                tmux_session: name("pult-2")
            }
        );
    }

    #[test]
    fn recheck_of_a_vanished_session_is_unknown() {
        assert!(is_unknown(&recheck(&start(), None)));
    }

    #[test]
    fn recheck_of_a_session_that_became_unknown_is_unknown() {
        let fresh = Session {
            liveness: SessionLiveness::Unknown,
            pids: vec![4242],
            ..not_running()
        };
        assert!(is_unknown(&recheck(&start(), Some(&fresh))));
    }

    #[test]
    fn recheck_never_turns_another_decision_into_start() {
        let other_id = Session {
            id: "1f2e3d4c-0000-4000-8000-000000000001".to_string(),
            ..not_running()
        };
        assert!(is_unknown(&recheck(&start(), Some(&other_id))));
        let before = elsewhere(ElsewhereReason::OtherTerminal);
        assert!(is_unknown(&recheck(&before, Some(&not_running()))));
        let before = unknown("its process could not be confirmed.");
        assert!(is_unknown(&recheck(&before, Some(&not_running()))));
    }

    #[test]
    fn start_argv_resumes_by_id() {
        assert_eq!(
            start_argv(ID),
            Some(vec![
                "claude".to_string(),
                "--resume".to_string(),
                ID.to_string()
            ])
        );
    }

    #[test]
    fn new_session_argv_prepends_claude() {
        assert_eq!(new_session_argv(&[]), Some(vec!["claude".to_string()]));
        let extra = ["--model".to_string(), "opus".to_string(), "-p".to_string()];
        assert_eq!(
            new_session_argv(&extra),
            Some(vec![
                "claude".to_string(),
                "--model".to_string(),
                "opus".to_string(),
                "-p".to_string()
            ])
        );
    }

    #[test]
    fn new_session_argv_refuses_to_resume() {
        for flag in [
            "--resume",
            "--resume=abc",
            "--continue",
            "--session-id",
            "--session-id=abc",
            "-r",
            "-c",
            "-pc",
        ] {
            let extra = ["--verbose".to_string(), flag.to_string()];
            assert_eq!(new_session_argv(&extra), None, "{flag}");
        }
    }

    #[test]
    fn messages_explain_elsewhere_and_unknown() {
        assert_eq!(
            elsewhere(ElsewhereReason::OtherTerminal)
                .message()
                .as_deref(),
            Some("Open in another terminal. Exit it there to open it here.")
        );
        assert_eq!(
            elsewhere(ElsewhereReason::BackgroundJob)
                .message()
                .as_deref(),
            Some("Background job \u{2014} open it from claude (agents view).")
        );
        assert_eq!(
            unknown("its process could not be confirmed.")
                .message()
                .as_deref(),
            Some(
                "Pult cannot tell whether this session is running: its process could not be confirmed."
            )
        );
        assert_eq!(start().message(), None);
        let attach = OpenAction::Attach {
            tmux_session: name("pult-1"),
        };
        assert_eq!(attach.message(), None);
    }

    #[test]
    fn serializes_as_a_tagged_object() {
        let cases = [
            (
                OpenAction::Attach {
                    tmux_session: name("pult-1"),
                },
                r#"{"action":"attach","tmuxSession":"pult-1"}"#,
            ),
            (
                elsewhere(ElsewhereReason::OtherTerminal),
                r#"{"action":"elsewhere","reason":"other_terminal"}"#,
            ),
            (
                elsewhere(ElsewhereReason::BackgroundJob),
                r#"{"action":"elsewhere","reason":"background_job"}"#,
            ),
            (
                start(),
                r#"{"action":"start","sessionId":"0b5e6c1a-7d2f-4e88-9a10-3c4d5e6f7a8b","cwd":"/home/dev/acme-api"}"#,
            ),
            (
                unknown("its tmux session is not known."),
                r#"{"action":"unknown","why":"its tmux session is not known."}"#,
            ),
        ];
        for (action, json) in cases {
            assert_eq!(serde_json::to_string(&action).unwrap(), json);
        }
    }
}
