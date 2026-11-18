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
