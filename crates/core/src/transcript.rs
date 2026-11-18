//! Reads one Claude Code session history file (`<session-id>.jsonl`) into the few facts the
//! session list shows: the titles, the first prompt, the folder, the git branch and the time
//! of the last record.
//!
//! The file is Claude Code's internal format and changes between versions, so the parser is
//! lenient: it streams the file line by line, silently skips lines that are not JSON objects,
//! records of unknown type and fields of an unexpected type, and never panics. Only the
//! current line is held in memory. Finding the files and caching the result live elsewhere.

use std::io::{self, BufRead};

use serde::de::{Deserializer, IgnoredAny};
use serde::{Deserialize, Serialize};
use serde_json::Value;

/// Longest first prompt kept, in characters.
pub const PROMPT_CHARS: usize = 120;

/// A line buffer that grew past this size is dropped after use instead of reused.
const KEEP_BUFFER: usize = 1 << 20;

/// What one history file says about its session. Every field is optional: a file may be
/// empty, cut short or written by a Claude Code version with a different format.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct TranscriptMeta {
    /// The last `custom-title` record (set by `/rename`).
    pub custom_title: Option<String>,
    /// The last `ai-title` record (the title Claude Code generated).
    pub ai_title: Option<String>,
    /// The first prompt the person typed, on one line, trimmed, at most [`PROMPT_CHARS`]
    /// characters.
    pub first_prompt: Option<String>,
    /// The last working folder seen (`cwd` of a record, or a `relocated` record).
    pub cwd: Option<String>,
    /// The last git branch seen (`HEAD` when Claude Code saw a detached head).
    pub git_branch: Option<String>,
    /// The newest record timestamp, as written (RFC 3339).
    pub last_timestamp: Option<String>,
    /// Number of lines that were JSON objects, known type or not.
    pub records: u64,
}

/// Reads a whole history file from `reader`. Only I/O errors fail; bad lines are skipped.
pub fn read_meta(mut reader: impl BufRead) -> io::Result<TranscriptMeta> {
    let mut meta = TranscriptMeta::default();
    let mut line = Vec::new();
    while reader.read_until(b'\n', &mut line)? > 0 {
        meta.add_line(&line);
        line.clear();
        if line.capacity() > KEEP_BUFFER {
            line = Vec::new();
        }
    }
    Ok(meta)
}

/// Combines the result for the start of a file (`older`) with the result for the lines
/// appended after it (`newer`), as if the whole file had been read at once.
pub fn merge(older: TranscriptMeta, newer: TranscriptMeta) -> TranscriptMeta {
    TranscriptMeta {
        custom_title: newer.custom_title.or(older.custom_title),
        ai_title: newer.ai_title.or(older.ai_title),
        first_prompt: older.first_prompt.or(newer.first_prompt),
        cwd: newer.cwd.or(older.cwd),
        git_branch: newer.git_branch.or(older.git_branch),
        last_timestamp: newest(older.last_timestamp, newer.last_timestamp),
        records: older.records.saturating_add(newer.records),
    }
}

impl TranscriptMeta {
    fn add_line(&mut self, line: &[u8]) {
        let Some(head) = parse_head(line) else {
            return;
        };
        self.records += 1;
        if head.timestamp.is_some() {
            self.last_timestamp = newest(self.last_timestamp.take(), head.timestamp.clone());
        }
        if let Some(cwd) = head.cwd.clone() {
            self.cwd = Some(cwd);
        }
        if let Some(branch) = head.git_branch.clone() {
            self.git_branch = Some(branch);
        }
        match head.kind.as_deref() {
            Some("custom-title") if head.custom_title.is_some() => {
                self.custom_title = head.custom_title;
            }
            Some("ai-title") if head.ai_title.is_some() => self.ai_title = head.ai_title,
            Some("relocated") if head.relocated_cwd.is_some() => self.cwd = head.relocated_cwd,
            Some("user") if self.first_prompt.is_none() && head.is_typed_prompt() => {
                self.first_prompt = typed_prompt(line);
            }
            _ => {}
        }
    }
}

/// The top-level fields of a record. Large fields (`message`, `toolUseResult`) are skipped
/// without being built.
#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct Head {
    #[serde(rename = "type", deserialize_with = "text")]
    kind: Option<String>,
    #[serde(deserialize_with = "text")]
    timestamp: Option<String>,
    #[serde(deserialize_with = "text")]
    cwd: Option<String>,
    #[serde(deserialize_with = "text")]
    git_branch: Option<String>,
    #[serde(deserialize_with = "text")]
    custom_title: Option<String>,
    #[serde(deserialize_with = "text")]
    ai_title: Option<String>,
    #[serde(deserialize_with = "text")]
    relocated_cwd: Option<String>,
    #[serde(deserialize_with = "flag")]
    is_meta: bool,
    #[serde(deserialize_with = "flag")]
    is_sidechain: bool,
    tool_use_result: Option<IgnoredAny>,
    #[serde(rename = "sourceToolUseID")]
    source_tool_use_id: Option<IgnoredAny>,
    origin: Option<Value>,
}

impl Head {
    /// Whether a `user` record may hold text the person typed: not a tool result, not a
    /// meta (synthetic) record, not a subagent's record, and not a message from a channel,
    /// a peer session or a task notification.
    fn is_typed_prompt(&self) -> bool {
        let origin = self
            .origin
            .as_ref()
            .and_then(|origin| origin.get("kind"))
            .and_then(Value::as_str);
        !self.is_meta
            && !self.is_sidechain
            && self.tool_use_result.is_none()
            && self.source_tool_use_id.is_none()
            && origin.is_none_or(|kind| kind == "human")
    }
}

#[derive(Deserialize)]
struct UserLine {
    #[serde(default)]
    message: Value,
}

fn parse_head(line: &[u8]) -> Option<Head> {
    // A struct also deserializes from a JSON array; only objects are records.
    if line.iter().find(|b| !b.is_ascii_whitespace()) != Some(&b'{') {
        return None;
    }
    serde_json::from_slice(line).ok()
}

/// A non-empty string, trimmed; any other value (or an empty string) becomes `None`.
fn text<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Option<String>, D::Error> {
    Ok(match Value::deserialize(deserializer)? {
        Value::String(s) if !s.trim().is_empty() => Some(s.trim().to_string()),
        _ => None,
    })
}

/// `true` only for a JSON `true`.
fn flag<'de, D: Deserializer<'de>>(deserializer: D) -> Result<bool, D::Error> {
    Ok(matches!(
        Value::deserialize(deserializer)?,
        Value::Bool(true)
    ))
}

/// The typed text of a `user` record: string content, or the text blocks of block content
/// (images ignored). A record with a tool result block holds none.
fn typed_prompt(line: &[u8]) -> Option<String> {
    let record: UserLine = serde_json::from_slice(line).ok()?;
    let parts: Vec<&str> = match record.message.get("content")? {
        Value::String(s) => vec![s.as_str()],
        Value::Array(blocks) => {
            if blocks.iter().any(|b| block_type(b) == Some("tool_result")) {
                return None;
            }
            blocks
                .iter()
                .filter(|b| block_type(b) == Some("text"))
                .filter_map(|b| b.get("text")?.as_str())
                .collect()
        }
        _ => return None,
    };
    let typed: Vec<&str> = parts.into_iter().filter(|s| is_typed(s)).collect();
    if typed.is_empty() {
        return None;
    }
    Some(one_line(&typed.join(" "), PROMPT_CHARS))
}

fn block_type(block: &Value) -> Option<&str> {
    block.get("type")?.as_str()
}

/// Text that Claude Code wrote rather than the person: empty, a tag-wrapped command or
/// reminder (`<command-name>`, `<system-reminder>`, ...), or an interruption marker.
fn is_typed(text: &str) -> bool {
    let text = text.trim_start();
    !text.is_empty() && !text.starts_with('<') && !text.starts_with("[Request interrupted")
}

/// Collapses all whitespace to single spaces and cuts to `max` characters.
fn one_line(text: &str, max: usize) -> String {
    // Each word is at least one character, so `max` words are always enough.
    let mut line = text
        .split_whitespace()
        .take(max)
        .collect::<Vec<_>>()
        .join(" ");
    if let Some((end, _)) = line.char_indices().nth(max) {
        line.truncate(end);
        line.truncate(line.trim_end().len());
    }
    line
}

/// The later of two timestamps; one that does not parse loses to one that does.
fn newest(a: Option<String>, b: Option<String>) -> Option<String> {
    let key_a = a.as_deref().and_then(instant);
    let key_b = b.as_deref().and_then(instant);
    match (key_a, key_b) {
        (_, None) => a,
        (None, Some(_)) => b,
        (Some(x), Some(y)) => {
            if y > x {
                b
            } else {
                a
            }
        }
    }
}

/// Parses `YYYY-MM-DDTHH:MM:SS[.fraction](Z|±HH:MM)` into UTC seconds and nanoseconds.
fn instant(ts: &str) -> Option<(i64, u32)> {
    let b = ts.as_bytes();
    if b.len() < 20
        || b[4] != b'-'
        || b[7] != b'-'
        || !matches!(b[10], b'T' | b't' | b' ')
        || b[13] != b':'
        || b[16] != b':'
    {
        return None;
    }
    let num = |from: usize, to: usize| -> Option<i64> {
        let digits = ts.get(from..to)?;
        digits
            .bytes()
            .all(|c| c.is_ascii_digit())
            .then(|| digits.parse().ok())?
    };
    let (year, month, day) = (num(0, 4)?, num(5, 7)?, num(8, 10)?);
    let (hour, minute, second) = (num(11, 13)?, num(14, 16)?, num(17, 19)?);
    if !(1..=12).contains(&month) || !(1..=31).contains(&day) || hour > 23 || minute > 59 {
        return None;
    }
    // Byte 19 follows the ASCII digits checked above, so it is a char boundary.
    let mut rest = &ts[19..];
    let mut nanos = 0;
    if let Some(fraction) = rest.strip_prefix('.') {
        let len = fraction.bytes().take_while(u8::is_ascii_digit).count();
        if len == 0 {
            return None;
        }
        let kept = len.min(9);
        nanos = fraction[..kept].parse::<u32>().ok()? * 10u32.pow((9 - kept) as u32);
        rest = &fraction[len..];
    }
    let offset = match rest.as_bytes() {
        [b'Z' | b'z'] => 0,
        [sign @ (b'+' | b'-'), h1, h2, b':', m1, m2]
            if [h1, h2, m1, m2].iter().all(|c| c.is_ascii_digit()) =>
        {
            let hours = i64::from((h1 - b'0') * 10 + (h2 - b'0'));
            let minutes = i64::from((m1 - b'0') * 10 + (m2 - b'0'));
            let secs = hours * 3600 + minutes * 60;
            if *sign == b'-' { -secs } else { secs }
        }
        _ => return None,
    };
    let days = days_from_civil(year, month, day);
    Some((
        days * 86_400 + hour * 3600 + minute * 60 + second - offset,
        nanos,
    ))
}

/// Days since 1970-01-01 of a proleptic Gregorian date (Howard Hinnant's algorithm).
fn days_from_civil(year: i64, month: i64, day: i64) -> i64 {
    let year = if month <= 2 { year - 1 } else { year };
    let era = year.div_euclid(400);
    let year_of_era = year - era * 400;
    let day_of_year = (153 * ((month + 9) % 12) + 2) / 5 + day - 1;
    let day_of_era = year_of_era * 365 + year_of_era / 4 - year_of_era / 100 + day_of_year;
    era * 146_097 + day_of_era - 719_468
}

#[cfg(test)]
mod tests {
    use super::*;

    const BASIC: &str = include_str!("../tests/fixtures/transcripts/basic.jsonl");
    const RENAMED: &str = include_str!("../tests/fixtures/transcripts/renamed.jsonl");
    const MESSY: &str = include_str!("../tests/fixtures/transcripts/messy.jsonl");

    fn read(text: &str) -> TranscriptMeta {
        read_meta(text.as_bytes()).unwrap()
    }

    fn user(content: &str) -> String {
        format!(r#"{{"type":"user","message":{{"role":"user","content":{content}}}}}"#)
    }

    fn prompt(lines: &[String]) -> Option<String> {
        read(&lines.join("\n")).first_prompt
    }

    #[test]
    fn reads_a_plain_session() {
        let meta = read(BASIC);
        assert_eq!(meta.custom_title, None);
        assert_eq!(meta.ai_title.as_deref(), Some("Fix flaky login test"));
        assert_eq!(
            meta.first_prompt.as_deref(),
            Some(
                "Fix the flaky login test in tests/auth_test.py, it fails about once in ten runs."
            )
        );
        assert_eq!(meta.cwd.as_deref(), Some("/home/dev/acme-api"));
        assert_eq!(meta.git_branch.as_deref(), Some("fix/login-test"));
        assert_eq!(
            meta.last_timestamp.as_deref(),
            Some("2026-03-14T09:21:40.512Z")
        );
        assert_eq!(meta.records, 15);
    }

    #[test]
    fn last_title_of_each_kind_wins() {
        let meta = read(RENAMED);
        assert_eq!(meta.custom_title.as_deref(), Some("acme billing export"));
        assert_eq!(meta.ai_title.as_deref(), Some("Add CSV export to billing"));
        assert_eq!(
            meta.first_prompt.as_deref(),
            Some("Add a CSV export to the billing page")
        );
        assert_eq!(meta.cwd.as_deref(), Some("/home/dev/acme-api-export"));
        assert_eq!(meta.git_branch.as_deref(), Some("feature/csv-export"));
    }

    #[test]
    fn survives_a_messy_file() {
        let meta = read(MESSY);
        assert_eq!(
            meta.first_prompt.as_deref(),
            Some("Why does the deploy script skip the migrations step? Look at scripts/deploy.sh")
        );
        assert_eq!(meta.ai_title.as_deref(), Some("Deploy skips migrations"));
        assert_eq!(meta.custom_title, None);
        assert_eq!(meta.cwd.as_deref(), Some("/home/dev/acme-api"));
        assert_eq!(meta.git_branch.as_deref(), Some("main"));
        // The unknown record with a later time still counts as activity.
        assert_eq!(
            meta.last_timestamp.as_deref(),
            Some("2026-05-02T18:00:00.000Z")
        );
        assert_eq!(meta.records, 12);
    }

    #[test]
    fn empty_input_gives_nothing() {
        assert_eq!(read(""), TranscriptMeta::default());
        assert_eq!(read("\n\n  \n"), TranscriptMeta::default());
    }

    #[test]
    fn skips_lines_that_are_not_json_objects() {
        let lines = [
            "not json",
            "{\"type\":\"ai-title\",\"aiTitle\":",
            "[\"ai-title\",\"Array title\"]",
            "42",
            "\"ai-title\"",
            "null",
        ];
        assert_eq!(read(&lines.join("\n")), TranscriptMeta::default());
        let bytes = b"{\"type\":\"ai-title\",\"aiTitle\":\"\xff\xfe\"}\n";
        assert_eq!(read_meta(&bytes[..]).unwrap(), TranscriptMeta::default());
    }

    #[test]
    fn counts_unknown_records_but_takes_nothing_from_them() {
        let meta = read(r#"{"type":"brand-new","aiTitle":"x","customTitle":"y"}"#);
        assert_eq!(meta.records, 1);
        assert_eq!(meta.ai_title, None);
        assert_eq!(meta.custom_title, None);
    }

    #[test]
    fn ignores_fields_of_an_unexpected_type() {
        let meta =
            read(r#"{"type":"ai-title","aiTitle":7,"cwd":["/x"],"gitBranch":null,"timestamp":1}"#);
        assert_eq!(meta.records, 1);
        assert_eq!(meta.ai_title, None);
        assert_eq!(meta.cwd, None);
        assert_eq!(meta.git_branch, None);
        assert_eq!(meta.last_timestamp, None);
        let meta = read(r#"{"type":5,"customTitle":"Ghost"}"#);
        assert_eq!(meta.records, 1);
        assert_eq!(meta.custom_title, None);
    }

    #[test]
    fn empty_titles_do_not_clear_earlier_ones() {
        let meta = read(
            "{\"type\":\"custom-title\",\"customTitle\":\"  kept  \"}\n\
             {\"type\":\"custom-title\",\"customTitle\":\"  \"}\n\
             {\"type\":\"ai-title\",\"aiTitle\":\"\"}\n\
             {\"type\":\"relocated\"}",
        );
        assert_eq!(meta.custom_title.as_deref(), Some("kept"));
        assert_eq!(meta.ai_title, None);
        assert_eq!(meta.cwd, None);
    }

    #[test]
    fn first_typed_prompt_wins() {
        let lines = [user(r#""First one""#), user(r#""Second one""#)];
        assert_eq!(prompt(&lines).as_deref(), Some("First one"));
    }

    #[test]
    fn skips_records_that_are_not_typed_prompts() {
        let skipped = [
            r#"{"type":"user","isMeta":true,"message":{"content":"meta"}}"#,
            r#"{"type":"user","isSidechain":true,"message":{"content":"subagent"}}"#,
            r#"{"type":"user","toolUseResult":{"stdout":"ok"},"message":{"content":"tool"}}"#,
            r#"{"type":"user","sourceToolUseID":"toolu_01","message":{"content":"skill"}}"#,
            r#"{"type":"user","origin":{"kind":"peer"},"message":{"content":"peer"}}"#,
            r#"{"type":"user","origin":{"kind":"channel"},"message":{"content":"channel"}}"#,
            r#"{"type":"user","message":{"content":"<command-name>/clear</command-name>"}}"#,
            r#"{"type":"user","message":{"content":"  <system-reminder>x</system-reminder>"}}"#,
            r#"{"type":"user","message":{"content":"[Request interrupted by user]"}}"#,
            r#"{"type":"user","message":{"content":"   \n\t "}}"#,
            r#"{"type":"user","message":{"content":42}}"#,
            r#"{"type":"user","message":"just a string"}"#,
            r#"{"type":"user"}"#,
            r#"{"type":"assistant","message":{"content":"assistant text"}}"#,
        ]
        .map(String::from);
        for line in &skipped {
            assert_eq!(prompt(std::slice::from_ref(line)), None, "{line}");
        }
        let mut lines = skipped.to_vec();
        lines.push(r#"{"type":"user","isMeta":false,"origin":{"kind":"human"},"message":{"content":"Real"}}"#.into());
        assert_eq!(prompt(&lines).as_deref(), Some("Real"));
    }

    #[test]
    fn an_origin_without_a_kind_is_allowed() {
        let line = r#"{"type":"user","origin":{"from":"x"},"message":{"content":"Hi"}}"#;
        assert_eq!(prompt(&[line.into()]).as_deref(), Some("Hi"));
        let line = r#"{"type":"user","origin":"human","message":{"content":"Hi"}}"#;
        assert_eq!(prompt(&[line.into()]).as_deref(), Some("Hi"));
    }

    #[test]
    fn reads_block_content() {
        let blocks = r#"[{"type":"image","source":{}},{"type":"text","text":"Explain\nthis"},{"type":"text","text":"<ide_selection>x</ide_selection>"},{"type":"text","text":"screenshot"}]"#;
        assert_eq!(
            prompt(&[user(blocks)]).as_deref(),
            Some("Explain this screenshot")
        );
    }

    #[test]
    fn skips_block_content_without_typed_text() {
        let cases = [
            r#"[{"type":"tool_result","tool_use_id":"toolu_01","content":"ok"},{"type":"text","text":"note"}]"#,
            r#"[{"type":"image","source":{}}]"#,
            r#"[{"type":"text","text":"<system-reminder>x</system-reminder>"}]"#,
            r#"[{"type":"text","text":7},{"type":"text"},"loose string",{"text":"untyped"}]"#,
            "[]",
        ];
        for content in cases {
            assert_eq!(prompt(&[user(content)]), None, "{content}");
        }
    }

    #[test]
    fn prompt_is_one_line_and_cut_on_a_char_boundary() {
        let long = "Почини ".repeat(40);
        let got = prompt(&[user(&format!("\"  {long}\""))]).unwrap();
        assert_eq!(got.chars().count(), PROMPT_CHARS);
        assert!(got.starts_with("Почини Почини"));
        assert!(!got.ends_with(' '));
        let words = "a  b\n\nc\td";
        assert_eq!(
            prompt(&[user(&format!("{words:?}"))]).as_deref(),
            Some("a b c d")
        );
    }

    #[test]
    fn cut_drops_trailing_space() {
        // The cut lands right after a word, before the space that followed it.
        assert_eq!(one_line("abc def", 4), "abc");
        assert_eq!(one_line("abc", 3), "abc");
        assert_eq!(one_line("ёжик", 2), "ёж");
    }

    #[test]
    fn handles_multi_megabyte_lines() {
        let huge = "x".repeat(5 << 20);
        let text = [
            format!(
                r#"{{"type":"assistant","cwd":"/home/dev/acme-api","message":{{"content":[{{"type":"text","text":"{huge}"}}]}}}}"#
            ),
            user(&format!("\"{huge}\"")),
            r#"{"type":"ai-title","aiTitle":"Big file"}"#.to_string(),
        ]
        .join("\n");
        let meta = read(&text);
        assert_eq!(meta.records, 3);
        assert_eq!(meta.cwd.as_deref(), Some("/home/dev/acme-api"));
        assert_eq!(meta.ai_title.as_deref(), Some("Big file"));
        assert_eq!(meta.first_prompt.unwrap().len(), PROMPT_CHARS);
    }

    #[test]
    fn passes_on_read_errors() {
        struct Broken;
        impl io::Read for Broken {
            fn read(&mut self, _: &mut [u8]) -> io::Result<usize> {
                Err(io::Error::other("disk gone"))
            }
        }
        let err = read_meta(io::BufReader::new(Broken)).unwrap_err();
        assert_eq!(err.to_string(), "disk gone");
    }

    #[test]
    fn merge_equals_reading_the_whole_file() {
        for text in [BASIC, RENAMED, MESSY] {
            let lines: Vec<&str> = text.lines().collect();
            for cut in 0..=lines.len() {
                let older = read(&lines[..cut].join("\n"));
                let newer = read(&lines[cut..].join("\n"));
                assert_eq!(merge(older, newer), read(text), "cut at line {cut}");
            }
        }
    }

    #[test]
    fn merge_keeps_older_values_the_newer_part_lacks() {
        let older = TranscriptMeta {
            custom_title: Some("old name".into()),
            ai_title: Some("old title".into()),
            first_prompt: Some("first".into()),
            cwd: Some("/home/dev/acme-api".into()),
            git_branch: Some("main".into()),
            last_timestamp: Some("2026-01-01T00:00:00Z".into()),
            records: u64::MAX,
        };
        let newer = TranscriptMeta {
            first_prompt: Some("later".into()),
            records: 1,
            ..TranscriptMeta::default()
        };
        let merged = merge(older.clone(), newer);
        assert_eq!(merged.first_prompt.as_deref(), Some("first"));
        assert_eq!(merged.records, u64::MAX);
        assert_eq!(
            TranscriptMeta {
                records: older.records,
                ..merged
            },
            older
        );
    }

    #[test]
    fn newest_timestamp_wins_whatever_the_order() {
        let meta = read(
            "{\"type\":\"x\",\"timestamp\":\"2026-02-01T10:00:00.000Z\"}\n\
             {\"type\":\"x\",\"timestamp\":\"2026-01-01T10:00:00.000Z\"}\n\
             {\"type\":\"x\",\"timestamp\":\"garbage\"}",
        );
        assert_eq!(
            meta.last_timestamp.as_deref(),
            Some("2026-02-01T10:00:00.000Z")
        );
        // 12:30+03:00 is 09:30Z, which is earlier than 10:00Z.
        let meta = read(
            "{\"type\":\"x\",\"timestamp\":\"2026-02-01T10:00:00Z\"}\n\
             {\"type\":\"x\",\"timestamp\":\"2026-02-01T12:30:00+03:00\"}",
        );
        assert_eq!(meta.last_timestamp.as_deref(), Some("2026-02-01T10:00:00Z"));
    }

    #[test]
    fn newest_prefers_a_parsable_timestamp() {
        let good = Some("2026-02-01T10:00:00Z".to_string());
        let bad = Some("yesterday".to_string());
        assert_eq!(newest(bad.clone(), good.clone()), good);
        assert_eq!(newest(good.clone(), bad.clone()), good);
        assert_eq!(newest(bad.clone(), None), bad);
        assert_eq!(newest(None, None), None);
    }

    #[test]
    fn parses_rfc3339_timestamps() {
        assert_eq!(instant("1970-01-01T00:00:00Z"), Some((0, 0)));
        assert_eq!(instant("1970-01-01t00:00:01z"), Some((1, 0)));
        assert_eq!(instant("1970-01-01 00:00:00.5Z"), Some((0, 500_000_000)));
        assert_eq!(
            instant("1970-01-01T00:00:00.1234567891Z"),
            Some((0, 123_456_789))
        );
        assert_eq!(instant("1970-01-01T03:00:00+03:00"), Some((0, 0)));
        assert_eq!(instant("1969-12-31T19:30:00-04:30"), Some((0, 0)));
        assert_eq!(instant("2000-03-01T00:00:00Z"), Some((951_868_800, 0)));
        assert_eq!(
            instant("2026-03-14T09:21:40.512Z"),
            Some((1_773_480_100, 512_000_000))
        );
    }

    #[test]
    fn rejects_malformed_timestamps() {
        for ts in [
            "",
            "2026-03-14",
            "2026/03/14T09:21:40Z",
            "2026-03/14T09:21:40Z",
            "2026-03-14X09:21:40Z",
            "2026-03-14T09-21:40Z",
            "2026-03-14T09:21-40Z",
            "2026-0a-14T09:21:40Z",
            "+026-03-14T09:21:40Z",
            "2026-13-14T09:21:40Z",
            "2026-00-14T09:21:40Z",
            "2026-03-00T09:21:40Z",
            "2026-03-32T09:21:40Z",
            "2026-03-14T24:21:40Z",
            "2026-03-14T09:60:40Z",
            "2026-03-14T09:21:40.Z",
            "2026-03-14T09:21:40",
            "2026-03-14T09:21:40ZZ",
            "2026-03-14T09:21:40+0300",
            "2026-03-14T09:21:40+03:0x",
            "2026-03-14T09:21:40 UTC",
            "2026-03-14T09:21:4ё",
        ] {
            assert_eq!(instant(ts), None, "{ts}");
        }
    }
}
