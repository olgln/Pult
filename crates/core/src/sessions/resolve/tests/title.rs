//! Title priority and clean-up.

use super::*;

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
fn the_users_title_and_archive_come_from_the_labels() {
    let mut h = history(ID_A);
    h.meta.custom_title = Some("Custom".to_string());
    let mut e = entry(10, Some(ID_A));
    e.name = Some("Name".to_string());
    let mut labels = Labels::default();
    labels.rename(ID_A, "Mine");
    labels.set_archived(ID_A, true);
    labels.rename(ID_B, "Other");
    let rows = resolve(&Sources {
        history: &[h, history(ID_C)],
        registry: &[(e, Liveness::Alive)],
        tmux: &[],
        hooks: &[],
        jobs: &[],
        seen: &Seen::default(),
        labels: &labels,
        now_ms: T0,
    });
    assert_eq!(rows.len(), 2, "a label alone never makes a row");
    let find = |id: &str| rows.iter().find(|r| r.id == id).unwrap();
    let (a, c) = (find(ID_A), find(ID_C));
    assert_eq!(
        (a.id.as_str(), a.title.as_str(), a.archived),
        (ID_A, "Mine", true)
    );
    assert_eq!(c.title, "Fix the login flow");
    assert!(!c.archived);
}

#[test]
fn detail_is_the_first_line_that_differs_from_the_title() {
    let with = |custom: Option<&str>, ai: Option<&str>, prompt: Option<&str>| {
        let mut h = history(ID_A);
        h.meta.custom_title = custom.map(str::to_string);
        h.meta.ai_title = ai.map(str::to_string);
        h.meta.first_prompt = prompt.map(str::to_string);
        run(&[h], &[], &[]).remove(0)
    };
    let row = with(Some("nightly"), Some("Fix  the\nbuild"), Some("Prompt"));
    assert_eq!(
        (row.title.as_str(), row.detail.as_deref()),
        ("nightly", Some("Fix the build"))
    );
    // The generated title is the title: the first prompt is the detail.
    let row = with(None, Some("Fix the build"), Some("  why does\tit fail "));
    assert_eq!(
        (row.title.as_str(), row.detail.as_deref()),
        ("Fix the build", Some("why does it fail"))
    );
    // Blank lines and lines equal to the title are skipped.
    let row = with(Some("same"), Some(" \n "), Some(" same "));
    assert_eq!(row.detail, None);
    let row = with(Some("same"), Some("same"), Some("Prompt"));
    assert_eq!(row.detail.as_deref(), Some("Prompt"));
    assert_eq!(with(Some("only"), None, None).detail, None);
    assert_eq!(with(None, None, None).detail, None);
    let json = serde_json::to_value(with(Some("nightly"), Some("Ai"), None)).unwrap();
    assert_eq!(json["detail"], "Ai");
}

#[test]
fn a_row_without_history_has_no_detail() {
    let mut e = entry(10, Some(ID_C));
    e.name = Some("Name".to_string());
    let rows = run(&[], &[(e, Liveness::Alive)], &[]);
    assert_eq!(
        (rows[0].title.as_str(), rows[0].detail.as_deref()),
        ("Name", None)
    );
}

#[test]
fn the_users_title_leaves_the_generated_one_as_detail() {
    let mut labels = Labels::default();
    labels.rename(ID_A, "Mine");
    let rows = resolve(&Sources {
        history: &[history(ID_A)],
        registry: &[],
        tmux: &[],
        hooks: &[],
        jobs: &[],
        seen: &Seen::default(),
        labels: &labels,
        now_ms: T0,
    });
    assert_eq!(rows[0].detail.as_deref(), Some("Fix the login flow"));
}
