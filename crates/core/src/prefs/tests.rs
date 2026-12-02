use super::*;
use crate::testing::TempDir;
use std::fs;
use std::os::unix::fs::PermissionsExt;

/// A field name, a bad value for it, and how that changes the expected prefs.
type BadField = (&'static str, &'static str, fn(&mut Prefs));

/// Writes `text` as the prefs file in a fresh folder and loads it back.
fn load_text(tag: &str, text: &str) -> Prefs {
    let dir = TempDir::new(tag);
    let path = dir.path().join("prefs.json");
    fs::write(&path, text).unwrap();
    Prefs::load(&path)
}

#[test]
fn defaults_match_the_ui_contract() {
    let prefs = Prefs::default();
    assert_eq!(
        serde_json::to_string(&prefs).unwrap(),
        r#"{"optionIsMeta":true,"renderer":"webgl","notifications":true}"#
    );
    assert_eq!(Renderer::default(), Renderer::Webgl);
}

#[test]
fn the_file_lives_in_the_pult_folder() {
    let home = Path::new("home");
    assert_eq!(prefs_file(home), home.join(".pult/prefs.json"));
}

#[test]
fn a_missing_or_invalid_file_gives_the_defaults() {
    let dir = TempDir::new("prefs-missing");
    assert_eq!(
        Prefs::load(&dir.path().join("prefs.json")),
        Prefs::default()
    );
    for text in ["", "{oops", "[1, 2]", "42", "null", "\"webgl\""] {
        assert_eq!(
            load_text("prefs-garbage", text),
            Prefs::default(),
            "{text:?}"
        );
    }
}

#[test]
fn save_writes_pretty_json_that_loads_back() {
    let dir = TempDir::new("prefs-save");
    let path = prefs_file(dir.path());
    let prefs = Prefs {
        option_is_meta: false,
        renderer: Renderer::Dom,
        notifications: false,
    };
    prefs.save(&path).unwrap();
    let text = fs::read_to_string(&path).unwrap();
    assert!(text.ends_with("}\n"), "{text:?}");
    assert!(text.contains("\n  \"renderer\": \"dom\""), "{text:?}");
    let mode = fs::metadata(&path).unwrap().permissions().mode() & 0o7777;
    assert_eq!(mode, 0o600);
    assert_eq!(Prefs::load(&path), prefs);
}

#[test]
fn save_no_longer_writes_the_history_count() {
    let dir = TempDir::new("prefs-save-no-history");
    let path = dir.path().join("prefs.json");
    fs::write(&path, r#"{"renderer":"dom","historyPerProject":9}"#).unwrap();
    let prefs = Prefs::load(&path);
    prefs.save(&path).unwrap();
    let text = fs::read_to_string(&path).unwrap();
    assert!(!text.contains("historyPerProject"), "{text:?}");
    assert_eq!(Prefs::load(&path), prefs);
}

#[test]
fn save_reports_a_folder_it_cannot_create() {
    let dir = TempDir::new("prefs-save-fails");
    fs::write(
        dir.path().join(".pult"),
        "a file where the folder should be",
    )
    .unwrap();
    assert!(Prefs::default().save(&prefs_file(dir.path())).is_err());
}

#[test]
fn each_bad_field_falls_back_on_its_own() {
    let good = r#""optionIsMeta":false,"renderer":"dom","notifications":false"#;
    let all_good = Prefs {
        option_is_meta: false,
        renderer: Renderer::Dom,
        notifications: false,
    };
    assert_eq!(load_text("prefs-good", &format!("{{{good}}}")), all_good);
    let cases: [BadField; 3] = [
        ("optionIsMeta", "\"yes\"", |p| p.option_is_meta = true),
        ("renderer", "\"canvas\"", |p| p.renderer = Renderer::Webgl),
        ("notifications", "1", |p| p.notifications = true),
    ];
    for (key, bad, fix) in cases {
        let mut expected = all_good.clone();
        fix(&mut expected);
        let swapped = good
            .split(',')
            .map(|pair| match pair.starts_with(&format!("\"{key}\"")) {
                true => format!("\"{key}\":{bad}"),
                false => pair.to_string(),
            })
            .collect::<Vec<_>>()
            .join(",");
        assert_eq!(
            load_text("prefs-bad", &format!("{{{swapped}}}")),
            expected,
            "{key}"
        );
        let dropped = good
            .split(',')
            .filter(|pair| !pair.starts_with(&format!("\"{key}\"")))
            .collect::<Vec<_>>()
            .join(",");
        assert_eq!(
            load_text("prefs-gone", &format!("{{{dropped}}}")),
            expected,
            "{key}"
        );
    }
}

#[test]
fn an_old_file_with_the_history_count_still_loads() {
    let text =
        r#"{"optionIsMeta":false,"renderer":"dom","notifications":false,"historyPerProject":12}"#;
    let expected = Prefs {
        option_is_meta: false,
        renderer: Renderer::Dom,
        notifications: false,
    };
    assert_eq!(load_text("prefs-old-history", text), expected);
}

#[test]
fn unknown_fields_are_ignored() {
    let text = r#"{"renderer":"dom","theme":"dark","nested":{"a":1}}"#;
    let expected = Prefs {
        renderer: Renderer::Dom,
        ..Prefs::default()
    };
    assert_eq!(load_text("prefs-unknown", text), expected);
}
