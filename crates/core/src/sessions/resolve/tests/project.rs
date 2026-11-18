//! Project display names.

use super::*;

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
