use serde_json::json;

use crate::hooks::settings::{diff, render};

#[test]
fn renders_pretty_json_with_two_spaces_and_a_final_newline() {
    let value = json!({ "b": [1, {}], "a": { "c": [] }, "s": "x" });
    assert_eq!(
        render(&value),
        "{\n  \"b\": [\n    1,\n    {}\n  ],\n  \"a\": {\n    \"c\": []\n  },\n  \"s\": \"x\"\n}\n"
    );
}

#[test]
fn equal_texts_give_an_empty_diff() {
    assert_eq!(diff("", ""), "");
    assert_eq!(diff("a\nb\n", "a\nb\n"), "");
}

#[test]
fn additions_to_an_empty_text() {
    assert_eq!(diff("", "a\nb\n"), "@@ line 1 @@\n+ a\n+ b\n");
}

#[test]
fn removal_of_everything() {
    assert_eq!(diff("a\nb\n", ""), "@@ line 1 @@\n- a\n- b\n");
}

#[test]
fn separate_hunks_name_their_line_in_before() {
    let before = "1\n2\n3\n4\n5\n6\n";
    let after = "1\nTWO\n3\n4\n5\n6\n7\n";
    assert_eq!(
        diff(before, after),
        "@@ line 2 @@\n- 2\n+ TWO\n@@ line 7 @@\n+ 7\n"
    );
}

#[test]
fn keeps_the_longest_common_part() {
    let before = "a\nb\nc\nd\n";
    let after = "a\nx\nc\nd\ny\nb\n";
    // Common: a, c, d. b is removed, x added before c; y and b added at the end.
    assert_eq!(
        diff(before, after),
        "@@ line 2 @@\n- b\n+ x\n@@ line 5 @@\n+ y\n+ b\n"
    );
}

#[test]
fn an_inserted_block_in_the_middle() {
    let before = "{\n  \"a\": 1\n}\n";
    let after = "{\n  \"a\": 1,\n  \"b\": 2\n}\n";
    assert_eq!(
        diff(before, after),
        "@@ line 2 @@\n-   \"a\": 1\n+   \"a\": 1,\n+   \"b\": 2\n"
    );
}
