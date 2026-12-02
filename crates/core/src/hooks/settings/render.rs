//! Turning settings back into text, and showing what an edit changes.

use serde_json::Value;

/// `value` as pretty JSON with a 2-space indent and one trailing newline, the way Claude
/// Code's `settings.json` is formatted.
pub fn render(value: &Value) -> String {
    let mut text = serde_json::to_string_pretty(value).expect("a JSON value always serializes");
    text.push('\n');
    text
}

/// The lines that differ between `before` and `after` (a longest-common-subsequence diff):
/// removed lines start with `- `, added ones with `+ `, and each run of changes is headed by
/// `@@ line N @@`, N being its 1-based line in `before`. Empty when the lines are equal.
pub fn diff(before: &str, after: &str) -> String {
    let old: Vec<&str> = before.lines().collect();
    let new: Vec<&str> = after.lines().collect();
    let common = common_suffix_lengths(&old, &new);
    let at = |i: usize, j: usize| common[i * (new.len() + 1) + j];
    let mut out = String::new();
    let (mut i, mut j) = (0, 0);
    let mut in_hunk = false;
    while i < old.len() || j < new.len() {
        if i < old.len() && j < new.len() && old[i] == new[j] {
            in_hunk = false;
            i += 1;
            j += 1;
            continue;
        }
        if !in_hunk {
            out.push_str(&format!("@@ line {} @@\n", i + 1));
            in_hunk = true;
        }
        if j == new.len() || (i < old.len() && at(i + 1, j) >= at(i, j + 1)) {
            out.push_str(&format!("- {}\n", old[i]));
            i += 1;
        } else {
            out.push_str(&format!("+ {}\n", new[j]));
            j += 1;
        }
    }
    out
}

/// `table[i * (new.len() + 1) + j]` is the length of the longest common subsequence of
/// `old[i..]` and `new[j..]`.
fn common_suffix_lengths(old: &[&str], new: &[&str]) -> Vec<usize> {
    let width = new.len() + 1;
    let mut table = vec![0; (old.len() + 1) * width];
    for i in (0..old.len()).rev() {
        for j in (0..new.len()).rev() {
            table[i * width + j] = if old[i] == new[j] {
                table[(i + 1) * width + j + 1] + 1
            } else {
                table[(i + 1) * width + j].max(table[i * width + j + 1])
            };
        }
    }
    table
}
