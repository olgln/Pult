//! `pult hooks status`.

use std::fs;
use std::process::ExitCode;

use pult_core::hooks::settings;
use serde_json::json;

use super::{Setup, display, foreign};
use crate::test_support::tree;

fn expected(setup: &Setup, state: &str, handler: &str) -> String {
    let places = setup.places();
    format!(
        "Pult hooks: {state}\nSettings file: {}\nHandler binary: {} ({handler})\n",
        display(&places.settings),
        display(&places.binary)
    )
}

#[test]
fn an_empty_home_has_nothing_installed_and_stays_empty() {
    let setup = Setup::new();
    let (code, out, err) = setup.hooks(&["status"]);
    assert_eq!(code, ExitCode::SUCCESS, "{err}");
    assert_eq!(out, expected(&setup, "not installed", "missing"));
    assert!(tree(setup.home.path()).is_empty());
}

#[test]
fn a_blank_or_foreign_settings_file_has_nothing_installed() {
    for text in ["  \n".to_string(), foreign()] {
        let setup = Setup::with_settings(&text);
        let (code, out, _) = setup.hooks(&["status"]);
        assert_eq!(code, ExitCode::SUCCESS);
        assert_eq!(out, expected(&setup, "not installed", "missing"));
    }
}

#[test]
fn after_install_everything_is_there() {
    let setup = Setup::with_settings(&foreign());
    assert_eq!(setup.hooks(&["install", "--yes"]).0, ExitCode::SUCCESS);
    let (code, out, _) = setup.hooks(&["status"]);
    assert_eq!(code, ExitCode::SUCCESS);
    assert_eq!(out, expected(&setup, "installed", "present"));
}

#[test]
fn missing_events_are_named() {
    let mut full = settings::install(&json!({})).unwrap();
    let hooks = full["hooks"].as_object_mut().unwrap();
    hooks.remove("Stop");
    hooks.remove("SessionEnd");
    let setup = Setup::with_settings(&settings::render(&full));
    let (code, out, _) = setup.hooks(&["status"]);
    assert_eq!(code, ExitCode::SUCCESS);
    assert_eq!(
        out,
        expected(
            &setup,
            "partly installed, missing: Stop, SessionEnd",
            "missing"
        )
    );
}

#[test]
fn invalid_settings_fail_and_stay_untouched() {
    let setup = Setup::with_settings("{ not json");
    let (code, out, err) = setup.hooks(&["status"]);
    assert_eq!(code, ExitCode::FAILURE);
    assert!(out.is_empty());
    assert!(
        err.starts_with("pult: the settings file is not valid JSON: "),
        "{err}"
    );
    assert_eq!(setup.settings(), "{ not json");
}

#[test]
fn an_unreadable_settings_file_fails() {
    let setup = Setup::new();
    // A folder where the file should be cannot be read as one.
    fs::create_dir_all(setup.places().settings).unwrap();
    let (code, _, err) = setup.hooks(&["status"]);
    assert_eq!(code, ExitCode::FAILURE);
    assert!(
        err.starts_with("pult: cannot read the settings file: "),
        "{err}"
    );
}
