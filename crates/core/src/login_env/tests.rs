//! The launchd check, the parser, the decision and asking a stand-in login shell (never the
//! user's own shell).

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use super::{
    FALLBACK_LANG, Failure, LoginEnv, changes, describe, is_utf8, launched_by_launchd, parse, read,
    recover, shell_path,
};
use crate::testing::TempDir;

const LOGIN_PATH: &str = "/opt/synthetic/bin:/usr/bin:/bin";

fn env(path: &str, lang: &str) -> LoginEnv {
    LoginEnv {
        path: path.into(),
        lang: lang.into(),
    }
}

fn pairs(list: &[(&str, &str)]) -> Vec<(String, String)> {
    list.iter()
        .map(|(n, v)| (n.to_string(), v.to_string()))
        .collect()
}

/// Writes an executable `sh` script named `shell` into `dir` with `body` after the shebang.
fn stand_in_shell(dir: &Path, body: &str) -> PathBuf {
    use std::os::unix::fs::PermissionsExt;
    let program = dir.join("shell");
    std::fs::write(&program, format!("#!/bin/sh\n{body}\n")).unwrap();
    std::fs::set_permissions(&program, std::fs::Permissions::from_mode(0o755)).unwrap();
    program
}

/// A login shell with noisy rc files: checks its arguments, prints noise (a decoy marker
/// too) to stdout and stderr, then runs the script it was given with synthetic values.
fn noisy_shell(dir: &Path) -> PathBuf {
    stand_in_shell(
        dir,
        &format!(
            "[ \"$1\" = -l ] && [ \"$2\" = -i ] && [ \"$3\" = -c ] && [ $# -eq 4 ] || exit 9\n\
             echo 'Welcome! __PULT_ENV__decoy__PULT_END__'\necho 'rc noise' >&2\n\
             PATH='{LOGIN_PATH}' LANG=xx_XX.UTF-8 /bin/sh -c \"$4\"\necho 'goodbye'"
        ),
    )
}

#[test]
fn only_parent_one_is_launchd() {
    assert!(launched_by_launchd(1));
    assert!(!launched_by_launchd(0));
    assert!(!launched_by_launchd(4242));
}

#[test]
fn utf8_locales_are_recognised_in_any_case() {
    assert!(is_utf8("en_US.UTF-8"));
    assert!(is_utf8("ru_RU.utf8"));
    assert!(is_utf8("C.Utf-8"));
    assert!(!is_utf8("C"));
    assert!(!is_utf8("en_US.ISO8859-1"));
    assert!(!is_utf8(""));
}

#[test]
fn shell_is_the_variable_or_zsh() {
    assert_eq!(
        shell_path(Some("/opt/synthetic/fish")),
        Path::new("/opt/synthetic/fish")
    );
    assert_eq!(shell_path(Some("")), Path::new("/bin/zsh"));
    assert_eq!(shell_path(None), Path::new("/bin/zsh"));
}

#[test]
fn parse_takes_the_last_marked_line_and_ignores_noise() {
    let out =
        "motd\n__PULT_ENV__old\tC__PULT_END__\n\n__PULT_ENV__/a:/b\tsv_SE.UTF-8__PULT_END__\nbye";
    assert_eq!(parse(out), Some(env("/a:/b", "sv_SE.UTF-8")));
    assert_eq!(parse("__PULT_ENV__\t__PULT_END__"), Some(env("", "")));
    assert_eq!(
        parse("__PULT_ENV__/a b/c\t__PULT_END__"),
        Some(env("/a b/c", ""))
    );
}

#[test]
fn parse_rejects_missing_or_garbled_lines() {
    assert_eq!(parse(""), None);
    assert_eq!(parse("just noise\n"), None);
    assert_eq!(parse("__PULT_ENV__/a\tC"), None, "no end marker");
    assert_eq!(parse("/a\tC__PULT_END__"), None, "no start marker");
    assert_eq!(parse("__PULT_ENV__/a C__PULT_END__"), None, "no tab");
    assert_eq!(parse("__PULT_ENV__/a\tC\tD__PULT_END__"), None, "two tabs");
    assert_eq!(
        parse("__PULT_ENV__/a\n/b\tC__PULT_END__"),
        None,
        "spans lines"
    );
}

#[test]
fn changes_take_the_login_values() {
    let login = env(LOGIN_PATH, "de_DE.UTF-8");
    assert_eq!(
        changes(Some("/usr/bin:/bin"), None, Some(&login)),
        pairs(&[("PATH", LOGIN_PATH), ("LANG", "de_DE.UTF-8")])
    );
    // A login UTF-8 LANG wins over a current one.
    assert_eq!(
        changes(None, Some("en_GB.UTF-8"), Some(&login)),
        pairs(&[("PATH", LOGIN_PATH), ("LANG", "de_DE.UTF-8")])
    );
}

#[test]
fn changes_leave_out_what_is_already_set() {
    let login = env(LOGIN_PATH, "de_DE.UTF-8");
    assert_eq!(
        changes(Some(LOGIN_PATH), Some("de_DE.UTF-8"), Some(&login)),
        []
    );
}

#[test]
fn changes_keep_the_current_path_when_the_login_one_is_empty() {
    assert_eq!(
        changes(Some("/usr/bin"), Some("en_GB.UTF-8"), Some(&env("", "C"))),
        []
    );
    assert_eq!(changes(Some("/usr/bin"), Some("en_GB.UTF-8"), None), []);
}

#[test]
fn changes_fall_back_to_a_utf8_lang() {
    // A non-UTF-8 login LANG: the current UTF-8 one stays.
    assert_eq!(changes(None, Some("en_GB.utf8"), Some(&env("", "C"))), []);
    // Neither is UTF-8, or there is none at all.
    let fallback = pairs(&[("LANG", FALLBACK_LANG)]);
    assert_eq!(changes(None, Some("C"), Some(&env("", "C"))), fallback);
    assert_eq!(changes(None, None, Some(&env("", ""))), fallback);
    assert_eq!(changes(None, None, None), fallback);
    assert_eq!(changes(None, Some(FALLBACK_LANG), None), []);
}

#[test]
fn read_ignores_the_noise_of_a_login_shell() {
    let dir = TempDir::new("login-env-noisy");
    let shell = noisy_shell(dir.path());
    let got = read(&shell, Duration::from_secs(5)).unwrap();
    assert_eq!(got, env(LOGIN_PATH, "xx_XX.UTF-8"));
}

#[test]
fn read_kills_a_shell_that_never_finishes() {
    let dir = TempDir::new("login-env-hang");
    let shell = stand_in_shell(dir.path(), "echo started\nexec /bin/sleep 30");
    let limit = Duration::from_millis(300);
    let started = Instant::now();
    let got = read(&shell, limit);
    assert!(
        matches!(got, Err(Failure::TimedOut(l)) if l == limit),
        "{got:?}"
    );
    assert!(
        started.elapsed() < limit + Duration::from_secs(2),
        "took too long"
    );
    assert_eq!(got.unwrap_err().to_string(), "no answer within 300 ms");
}

#[test]
fn read_reports_a_failing_shell() {
    let dir = TempDir::new("login-env-fail");
    let shell = stand_in_shell(dir.path(), "echo '__PULT_ENV__/a\tC__PULT_END__'\nexit 3");
    let got = read(&shell, Duration::from_secs(5));
    assert!(
        matches!(&got, Err(Failure::Exited(s)) if s.code() == Some(3)),
        "{got:?}"
    );
    assert!(got.unwrap_err().to_string().starts_with("it failed ("));
}

#[test]
fn read_reports_output_without_the_marker() {
    let dir = TempDir::new("login-env-silent");
    let shell = stand_in_shell(dir.path(), "echo 'no script here'");
    let got = read(&shell, Duration::from_secs(5));
    assert!(matches!(got, Err(Failure::NoMarker)), "{got:?}");
    assert_eq!(
        got.unwrap_err().to_string(),
        "its output had no environment line"
    );
}

#[test]
fn read_reports_a_missing_shell() {
    let dir = TempDir::new("login-env-missing");
    let got = read(&dir.path().join("no-such-shell"), Duration::from_secs(5));
    assert!(matches!(got, Err(Failure::Io(_))), "{got:?}");
    assert!(
        got.unwrap_err()
            .to_string()
            .starts_with("could not run it: ")
    );
}

#[test]
fn recover_asks_the_shell_in_the_variable() {
    let dir = TempDir::new("login-env-recover");
    let shell = noisy_shell(dir.path());
    let shell = shell.to_str().unwrap().to_string();
    let var = |name: &str| match name {
        "SHELL" => Some(shell.clone()),
        "PATH" => Some("/usr/bin:/bin".to_string()),
        _ => None,
    };
    assert_eq!(
        recover(var),
        pairs(&[("PATH", LOGIN_PATH), ("LANG", "xx_XX.UTF-8")])
    );
}

#[test]
fn describe_counts_folders_and_names_what_was_set() {
    let set = pairs(&[("PATH", LOGIN_PATH), ("LANG", "xx_XX.UTF-8")]);
    assert_eq!(
        describe("/bin/sh", &Ok(env(LOGIN_PATH, "xx_XX.UTF-8")), &set),
        "environment from the login shell /bin/sh (PATH with 3 folders, LANG \"xx_XX.UTF-8\"); \
         set PATH, LANG"
    );
    assert_eq!(
        describe("/bin/sh", &Err(Failure::NoMarker), &[]),
        "environment not taken from the login shell /bin/sh: its output had no environment \
         line; set nothing"
    );
}
