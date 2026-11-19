//! The job registry from the `jobs` fixture: which files are read, how each state's summary
//! is chosen, and which job wins a conversation.

use std::cell::RefCell;

use super::*;
use crate::testing::{TempDir, fixture};

/// `2026-03-01T09:30:00Z`.
const T0: u64 = 1_772_357_400_000;

/// The conversation id `00000000-0000-4000-8000-0000000a<n>`.
fn id(n: &str) -> String {
    format!("00000000-0000-4000-8000-0000000a{n}")
}

/// The job on conversation `n`; panics when there is none.
fn job(jobs: &[Job], n: &str) -> Job {
    let id = id(n);
    jobs.iter()
        .find(|j| j.session_id == id)
        .cloned()
        .unwrap_or_else(|| panic!("no job on {id}"))
}

fn summary(text: &str) -> Option<String> {
    Some(text.to_string())
}

#[test]
fn reads_one_job_per_conversation_sorted() {
    let jobs = read_dir(&fixture("jobs"));
    let ids: Vec<&str> = jobs.iter().map(|j| j.session_id.as_str()).collect();
    // Skipped: no conversation (0006), cut short (0007), an array (0008), no state file
    // (0011), a folder name that is not a job id (0015), plain files beside the folders.
    // 0010 moved to conversation 0009.
    let expected: Vec<String> = [
        "0001", "0002", "0003", "0004", "0005", "0009", "0013", "0014",
    ]
    .map(id)
    .to_vec();
    assert_eq!(ids, expected);
    for j in &jobs {
        assert!(!j.session_id.contains("WAS-READ"), "{j:?}");
    }
}

#[test]
fn a_working_job_is_on_its_resumed_conversation() {
    let j = job(&read_dir(&fixture("jobs")), "0001");
    assert_eq!(
        j,
        Job {
            job_id: "a0000001".to_string(),
            session_id: id("0001"),
            state: JobState::Working,
            summary: summary("running the test suite"),
            updated_at: Some(T0 + 250),
        }
    );
}

#[test]
fn a_blocked_job_says_what_it_needs() {
    let jobs = read_dir(&fixture("jobs"));
    let blocked = job(&jobs, "0002");
    assert_eq!(blocked.state, JobState::Blocked);
    assert_eq!(blocked.summary, summary("Approve the deploy to staging"));
    assert_eq!(blocked.updated_at, Some(T0 + 60_000));
    // A blank `needs` falls back to the status line.
    let blank = job(&jobs, "0014");
    assert_eq!(blank.state, JobState::Blocked);
    assert_eq!(blank.summary, summary("Waiting for review"));
    assert_eq!(blank.updated_at, None);
}

#[test]
fn a_done_job_shows_its_result_or_its_status_line() {
    let jobs = read_dir(&fixture("jobs"));
    let with_result = job(&jobs, "0003");
    assert_eq!(with_result.state, JobState::Done);
    assert_eq!(with_result.summary, summary("All 42 tests passed."));
    let without = job(&jobs, "0004");
    assert_eq!(without.state, JobState::Done);
    assert_eq!(without.summary, summary("Cleaned up the build folder"));
}

#[test]
fn unknown_values_and_wrong_types_read_as_absent() {
    let jobs = read_dir(&fixture("jobs"));
    // `paused`, a blank status line, an empty `resumeSessionId`, a time that does not parse.
    let paused = job(&jobs, "0005");
    assert_eq!(paused.state, JobState::Other);
    assert_eq!(paused.summary, None);
    assert_eq!(paused.updated_at, None);
    // A number for `state` and `updatedAt`, a list for `detail`, a string for `output`.
    let odd = job(&jobs, "0013");
    assert_eq!(odd.state, JobState::Other);
    assert_eq!(odd.summary, None, "`needs` counts only for a blocked job");
    assert_eq!(odd.updated_at, None);
}

#[test]
fn the_job_updated_last_wins_a_conversation() {
    let j = job(&read_dir(&fixture("jobs")), "0009");
    assert_eq!(j.job_id, "a0000010", "the job folder that won");
    assert_eq!(j.state, JobState::Done);
    assert_eq!(j.summary, summary("Second run finished."));
    assert_eq!(j.updated_at, Some(T0 + 1_800_000));

    let at = |detail: &str, updated_at: Option<u64>| Job {
        job_id: detail.to_string(),
        session_id: id("0100"),
        state: JobState::Working,
        summary: summary(detail),
        updated_at,
    };
    let (old, new, none) = (at("old", Some(1)), at("new", Some(2)), at("none", None));
    for order in [
        vec![old.clone(), new.clone()],
        vec![new.clone(), old.clone()],
        vec![none.clone(), new.clone(), none.clone()],
    ] {
        assert_eq!(newest_per_conversation(order), std::slice::from_ref(&new));
    }
    // On a tie the first one stays.
    let twin = at("twin", Some(2));
    assert_eq!(newest_per_conversation([new.clone(), twin]), [new]);
}

#[test]
fn opens_nothing_but_state_files_in_job_folders() {
    let opened = RefCell::new(Vec::new());
    let jobs = read_dir_with(&fixture("jobs"), |path| {
        let rel = path.strip_prefix(fixture("jobs")).unwrap();
        opened.borrow_mut().push(rel.to_string_lossy().into_owned());
        read_small_file(path, MAX_FILE_BYTES)
    });
    assert_eq!(jobs.len(), 8);
    let opened = opened.into_inner();
    assert_eq!(opened.len(), 13, "{opened:?}");
    for rel in &opened {
        let (folder, file) = rel.split_once('/').unwrap();
        assert!(folder.starts_with('a') && !folder.contains('.'), "{rel}");
        assert_eq!(file, STATE_FILE, "{rel}");
    }
}

#[test]
fn a_missing_folder_or_an_odd_state_file_gives_nothing() {
    let tmp = TempDir::new("jobs");
    assert!(read_dir(&tmp.path().join("missing")).is_empty());
    assert!(read_dir(&fixture("jobs/pins.json")).is_empty());
    // A `state.json` that is a folder or too big is not read.
    std::fs::create_dir_all(tmp.path().join("j1/state.json")).unwrap();
    std::fs::create_dir_all(tmp.path().join("j2")).unwrap();
    let big = format!(
        r#"{{"sessionId":"{}","pad":"{}"}}"#,
        id("0200"),
        "x".repeat(MAX_FILE_BYTES as usize)
    );
    std::fs::write(tmp.path().join("j2").join(STATE_FILE), big).unwrap();
    assert!(read_dir(tmp.path()).is_empty());
}

#[test]
fn only_folders_named_like_a_job_id_are_read() {
    let tmp = TempDir::new("jobs");
    let state = |n: &str| format!(r#"{{"sessionId":"{}"}}"#, id(n));
    for (folder, n) in [("0c3f563e", "0301"), ("-rf", "0302"), ("a b", "0303")] {
        std::fs::create_dir_all(tmp.path().join(folder)).unwrap();
        std::fs::write(tmp.path().join(folder).join(STATE_FILE), state(n)).unwrap();
    }
    let jobs = read_dir(tmp.path());
    let found: Vec<(&str, &str)> = jobs
        .iter()
        .map(|j| (j.job_id.as_str(), j.session_id.as_str()))
        .collect();
    assert_eq!(found, [("0c3f563e", id("0301").as_str())]);

    assert!(is_job_id("0c3f563e") && is_job_id("a_b-c"));
    for refused in [
        "",
        "-x",
        "--force-remove-worktree",
        "a/b",
        "..",
        "a.b",
        "a b",
    ] {
        assert!(!is_job_id(refused), "{refused:?}");
    }
}

#[test]
fn states_serialize_to_snake_case() {
    for (state, name) in [
        (JobState::Working, "working"),
        (JobState::Done, "done"),
        (JobState::Blocked, "blocked"),
        (JobState::Other, "other"),
    ] {
        assert_eq!(serde_json::to_value(state).unwrap(), name);
        let back: JobState = serde_json::from_value(name.into()).unwrap();
        assert_eq!(back, state);
    }
}
