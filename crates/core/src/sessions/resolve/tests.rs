//! `resolve()` as a whole: one row per conversation from the three sources, in order, and in
//! the shape the UI reads. The rules of single fields are tested next to their module.

use std::path::PathBuf;

use super::*;
use crate::history::TranscriptMeta;
use crate::processes::TmuxLocation;
use crate::sessions::model::{Place, ProcessKind, Status};

mod activity;
mod continuation;
mod hooks;
mod job;
mod process;
mod project;
mod spare;
mod stub;
mod title;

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
            messages: 2,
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
        kind: ProcessKind::Interactive,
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
        hooks: &[],
        jobs: &[],
        seen: &Seen::default(),
        labels: &Labels::default(),
        now_ms: T0,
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

/// The fields of `Session` in `ui/src/lib/sessions/model/session.ts`.
const UI_FIELDS: [&str; 13] = [
    "id",
    "title",
    "detail",
    "project",
    "branch",
    "status",
    "since",
    "place",
    "doing",
    "error",
    "subagents",
    "archived",
    "job",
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
        "detail": null,
        "project": "acme-api",
        "cwd": CWD,
        "branch": "main",
        "status": "working",
        "since": T0 + 1_000,
        "place": "pult",
        "doing": null,
        "error": null,
        "subagents": 0,
        "liveness": "alive",
        "conflict": false,
        "pids": [4242],
        "tmuxSession": "pult-1",
        "kind": "interactive",
        "archived": false,
        "job": null,
    });
    assert_eq!(json, expected);
    let object = json.as_object().unwrap();
    for field in UI_FIELDS {
        assert!(object.contains_key(field), "missing {field}");
    }
    let back: Session = serde_json::from_value(json).unwrap();
    assert_eq!(back, row);
}
