//! The `claude` argument vectors: resume by a plain id, new sessions never resume.

use super::*;

#[test]
fn start_argv_resumes_by_id() {
    assert_eq!(
        start_argv(ID),
        Some(vec![
            "claude".to_string(),
            "--resume".to_string(),
            ID.to_string()
        ])
    );
}

#[test]
fn new_session_argv_prepends_claude() {
    assert_eq!(new_session_argv(&[]), Some(vec!["claude".to_string()]));
    let extra = ["--model".to_string(), "opus".to_string(), "-p".to_string()];
    assert_eq!(
        new_session_argv(&extra),
        Some(vec![
            "claude".to_string(),
            "--model".to_string(),
            "opus".to_string(),
            "-p".to_string()
        ])
    );
}

#[test]
fn new_session_argv_refuses_to_resume() {
    for flag in [
        "--resume",
        "--resume=abc",
        "--continue",
        "--session-id",
        "--session-id=abc",
        "-r",
        "-c",
        "-pc",
    ] {
        let extra = ["--verbose".to_string(), flag.to_string()];
        assert_eq!(new_session_argv(&extra), None, "{flag}");
    }
}
