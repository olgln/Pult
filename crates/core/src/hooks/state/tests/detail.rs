use super::load;
use crate::hooks::state::detail;
use crate::hooks::state::detail::clip;
use serde_json::{Value, json};

fn of(tool: &str, input: Value) -> Option<String> {
    detail(tool, Some(&input))
}

#[test]
fn picks_one_field_per_known_tool() {
    let cases = [
        (
            "Bash",
            json!({"command": "ls -la", "description": "List"}),
            "ls -la",
        ),
        (
            "Read",
            json!({"file_path": "/work/demo/a.rs"}),
            "/work/demo/a.rs",
        ),
        (
            "Edit",
            json!({"file_path": "/work/demo/b.rs", "new_string": "x"}),
            "/work/demo/b.rs",
        ),
        (
            "Write",
            json!({"file_path": "/work/demo/c.rs", "content": "x"}),
            "/work/demo/c.rs",
        ),
        (
            "MultiEdit",
            json!({"file_path": "/work/demo/d.rs", "edits": []}),
            "/work/demo/d.rs",
        ),
        (
            "NotebookEdit",
            json!({"notebook_path": "/work/demo/n.ipynb"}),
            "/work/demo/n.ipynb",
        ),
        (
            "Grep",
            json!({"pattern": "fn main", "path": "/work"}),
            "fn main",
        ),
        ("Glob", json!({"pattern": "**/*.rs"}), "**/*.rs"),
        (
            "WebFetch",
            json!({"url": "https://example.com/a", "prompt": "p"}),
            "https://example.com/a",
        ),
        ("WebSearch", json!({"query": "tauri docs"}), "tauri docs"),
        (
            "Agent",
            json!({"description": "Find tests", "prompt": "p"}),
            "Find tests",
        ),
        (
            "Task",
            json!({"description": "Review", "prompt": "p"}),
            "Review",
        ),
    ];
    for (tool, input, want) in cases {
        assert_eq!(of(tool, input).as_deref(), Some(want), "{tool}");
    }
}

#[test]
fn never_uses_contents_or_prompts() {
    assert_eq!(of("Write", json!({"content": "SECRET"})), None);
    assert_eq!(
        of("Edit", json!({"old_string": "a", "new_string": "SECRET"})),
        None
    );
    assert_eq!(of("Agent", json!({"prompt": "SECRET"})), None);
    assert_eq!(of("WebFetch", json!({"prompt": "SECRET"})), None);
    let edit = load("pre_tool_use_edit");
    let shown = detail("Edit", edit.tool_input.as_ref()).unwrap();
    assert_eq!(shown, "/work/demo/src/main.rs");
}

#[test]
fn unknown_tools_and_missing_or_odd_arguments_give_nothing() {
    assert_eq!(of("TodoWrite", json!({"todos": []})), None);
    assert_eq!(of("mcp__demo__tool", json!({"command": "x"})), None);
    assert_eq!(of("", json!({"command": "x"})), None);
    assert_eq!(detail("Bash", None), None);
    assert_eq!(of("Bash", json!({})), None);
    assert_eq!(of("Bash", json!({"command": 42})), None);
    assert_eq!(of("Bash", json!("ls")), None);
    assert_eq!(of("Bash", json!({"command": ""})), None);
    assert_eq!(of("Bash", json!({"command": " \n\t "})), None);
}

#[test]
fn urls_lose_their_query_and_fragment() {
    let url = |u: &str| of("WebFetch", json!({ "url": u }));
    assert_eq!(
        url("https://example.com/p?token=x").as_deref(),
        Some("https://example.com/p")
    );
    assert_eq!(
        url("https://example.com/p#top").as_deref(),
        Some("https://example.com/p")
    );
    assert_eq!(
        url("https://example.com/p#a?b").as_deref(),
        Some("https://example.com/p")
    );
    assert_eq!(url("?only=query"), None);
    let request = load("permission_request");
    assert_eq!(
        detail("WebFetch", request.tool_input.as_ref()).as_deref(),
        Some("https://example.com/docs/page")
    );
}

#[test]
fn whitespace_collapses() {
    let input = load("pre_tool_use");
    assert_eq!(
        detail("Bash", input.tool_input.as_ref()).as_deref(),
        Some("cargo test --workspace")
    );
    assert_eq!(clip("  a \r\n\t b  ", 60).as_deref(), Some("a b"));
}

#[test]
fn long_texts_are_cut_by_characters() {
    let exact = "x".repeat(60);
    assert_eq!(clip(&exact, 60), Some(exact.clone()));
    let long = format!("{exact}y");
    assert_eq!(clip(&long, 60), Some(format!("{exact}…")));
    let wide = "й".repeat(61);
    let cut = clip(&wide, 60).unwrap();
    assert_eq!(cut.chars().count(), 61);
    assert!(cut.ends_with('…'));
    assert_eq!(
        clip(&format!("{} tail", "a".repeat(59)), 60),
        Some(format!("{}…", "a".repeat(59)))
    );
    let command = format!("echo {}", "z".repeat(100));
    let shown = of("Bash", json!({ "command": command })).unwrap();
    assert_eq!(shown.chars().count(), 61);
    assert!(shown.starts_with("echo zzz") && shown.ends_with('…'));
}
