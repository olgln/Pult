//! Collapsing whitespace and cutting by characters.

use super::{collapse, collapse_by, cut, cut_with_ellipsis, one_line};

#[test]
fn collapse_joins_words_with_one_space() {
    assert_eq!(collapse("  a \r\n\t b  "), "a b");
    assert_eq!(collapse("one"), "one");
    assert_eq!(collapse(" \n\t "), "");
    assert_eq!(collapse(""), "");
    // Unicode whitespace counts too.
    assert_eq!(collapse("a\u{a0}\u{2003}b"), "a b");
}

#[test]
fn one_line_is_none_when_nothing_is_left() {
    assert_eq!(one_line("  a \n b "), Some("a b".to_string()));
    assert_eq!(one_line(" \n\t "), None);
    assert_eq!(one_line(""), None);
}

#[test]
fn collapse_by_splits_at_any_gap() {
    let gap = |c: char| c.is_whitespace() || c.is_control();
    assert_eq!(collapse_by("a\u{7}b\u{1b}[0m  c", gap), "a b [0m c");
    assert_eq!(collapse_by("\u{0}\u{7f}", gap), "");
    assert_eq!(collapse_by("a\u{7}b", char::is_whitespace), "a\u{7}b");
    assert_eq!(collapse_by("x,,y,", |c| c == ','), "x y");
}

#[test]
fn cut_counts_characters_and_trims_the_cut_end() {
    assert_eq!(cut("abc", 3), "abc");
    assert_eq!(cut("abc", 5), "abc");
    assert_eq!(cut("abc def", 4), "abc");
    assert_eq!(cut("abc def", 5), "abc d");
    assert_eq!(cut("ёжик", 2), "ёж");
    assert_eq!(cut("abc", 0), "");
    assert_eq!(cut("", 0), "");
    // Text that is not cut keeps its trailing whitespace.
    assert_eq!(cut("ab ", 3), "ab ");
}

#[test]
fn cut_with_ellipsis_marks_a_cut() {
    assert_eq!(cut_with_ellipsis("abc", 3), "abc");
    assert_eq!(cut_with_ellipsis("abcd", 3), "abc…");
    assert_eq!(cut_with_ellipsis("ab cd", 3), "ab…");
    assert_eq!(cut_with_ellipsis("ёжик", 2), "ёж…");
    assert_eq!(cut_with_ellipsis("a", 0), "…");
    assert_eq!(cut_with_ellipsis("", 0), "");
}
