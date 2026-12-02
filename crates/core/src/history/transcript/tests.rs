use super::prompt::one_line;
use super::*;

const BASIC: &str = include_str!("../../../tests/fixtures/transcripts/basic.jsonl");
const RENAMED: &str = include_str!("../../../tests/fixtures/transcripts/renamed.jsonl");
const MESSY: &str = include_str!("../../../tests/fixtures/transcripts/messy.jsonl");
const STUB: &str = include_str!("../../../tests/fixtures/transcripts/stub.jsonl");
const CONTINUED: &str = include_str!("../../../tests/fixtures/transcripts/continued.jsonl");
/// A later `continued-in` record whose time is missing: target and time come from it alone.
const CONTINUED_UNTIMED: &str = "\
{\"type\":\"continued-in\",\"timestamp\":\"2026-04-10T08:01:00.000Z\",\"continuedInSessionId\":\"9d8e7f60-1111-4a2b-8c3d-4e5f6a7b8c01\"}
{\"type\":\"user\",\"timestamp\":\"2026-04-10T08:02:00.000Z\",\"message\":{\"role\":\"user\",\"content\":\"go on\"}}
{\"type\":\"continued-in\",\"timestamp\":\"soon\",\"continuedInSessionId\":\"9d8e7f60-2222-4a2b-8c3d-4e5f6a7b8c02\"}
";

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
        Some("Fix the flaky login test in tests/auth_test.py, it fails about once in ten runs.")
    );
    assert_eq!(meta.cwd.as_deref(), Some("/home/dev/acme-api"));
    assert_eq!(meta.git_branch.as_deref(), Some("fix/login-test"));
    assert_eq!(
        meta.last_timestamp.as_deref(),
        Some("2026-03-14T09:21:40.512Z")
    );
    assert_eq!(meta.records, 15);
    assert_eq!(meta.messages, 8);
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
    assert_eq!(meta.messages, 3);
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
    // The cut `user` line is not a record, so not a message.
    assert_eq!(meta.messages, 7);
}

#[test]
fn a_stub_with_only_titles_has_no_messages() {
    let meta = read(STUB);
    assert_eq!(meta.custom_title.as_deref(), Some("acme nightly"));
    assert_eq!((meta.records, meta.messages), (2, 0));
    assert_eq!((meta.cwd, meta.first_prompt), (None, None));
    assert_eq!(meta.continued_in, None);
}

#[test]
fn only_user_and_assistant_records_are_messages() {
    let lines = [
        r#"{"type":"user","isMeta":true}"#,
        r#"{"type":"assistant","message":{"role":"assistant","content":[]}}"#,
        r#"{"type":"system"}"#,
        r#"{"type":"summary","summary":"user"}"#,
        r#"{"type":["user"]}"#,
        r#"{"message":{"type":"assistant"}}"#,
    ];
    let meta = read(&lines.join("\n"));
    assert_eq!((meta.records, meta.messages), (6, 2));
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
    lines.push(
        r#"{"type":"user","isMeta":false,"origin":{"kind":"human"},"message":{"content":"Real"}}"#
            .into(),
    );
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
fn last_continued_in_record_wins() {
    let meta = read(CONTINUED);
    // A number, a missing or an empty id is skipped; the field on another record type too.
    assert_eq!(
        meta.continued_in.as_deref(),
        Some("9d8e7f60-2222-4a2b-8c3d-4e5f6a7b8c02")
    );
    // `2026-04-10T08:04:00.000Z`, the time of that record, not of a later skipped one.
    assert_eq!(meta.continued_at, Some(1_775_808_240_000));
    assert_eq!(meta.ai_title.as_deref(), Some("Fix failing tests"));
    assert_eq!((meta.records, meta.messages), (9, 3));
    assert_eq!(
        meta.last_timestamp.as_deref(),
        Some("2026-04-10T08:05:00.000Z")
    );
    assert_eq!(read(BASIC).continued_in, None);
    assert_eq!(read(BASIC).continued_at, None);
}

#[test]
fn the_continuation_time_comes_from_the_same_record() {
    let meta = read(CONTINUED_UNTIMED);
    assert_eq!(
        meta.continued_in.as_deref(),
        Some("9d8e7f60-2222-4a2b-8c3d-4e5f6a7b8c02")
    );
    assert_eq!(meta.continued_at, None);
    assert_eq!(meta.messages, 1);
}

#[test]
fn merge_equals_reading_the_whole_file() {
    for text in [BASIC, RENAMED, MESSY, CONTINUED, CONTINUED_UNTIMED] {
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
        messages: u64::MAX,
        continued_in: Some("9d8e7f60-1111-4a2b-8c3d-4e5f6a7b8c01".into()),
        continued_at: Some(1_775_808_240_000),
    };
    let newer = TranscriptMeta {
        first_prompt: Some("later".into()),
        records: 1,
        messages: 1,
        ..TranscriptMeta::default()
    };
    let merged = merge(older.clone(), newer);
    assert_eq!(merged.first_prompt.as_deref(), Some("first"));
    assert_eq!(merged.records, u64::MAX);
    assert_eq!(merged.messages, u64::MAX);
    assert_eq!(
        TranscriptMeta {
            records: older.records,
            messages: older.messages,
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
