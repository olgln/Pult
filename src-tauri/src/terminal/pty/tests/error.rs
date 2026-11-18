//! Every PTY error explains itself in words for the UI.

use super::super::PtyError;

#[test]
fn errors_explain_themselves() {
    let cases = [
        (PtyError::EmptyCommand, "no command to run"),
        (
            PtyError::InvalidSize { cols: 0, rows: 1 },
            "invalid terminal size 0x1",
        ),
        (PtyError::Open("x".into()), "could not open a PTY: x"),
        (
            PtyError::Spawn("x".into()),
            "could not start the command: x",
        ),
        (PtyError::Resize("x".into()), "could not resize the PTY: x"),
        (PtyError::Closed, "the terminal is closed"),
    ];
    for (error, text) in cases {
        assert_eq!(error.to_string(), text);
    }
}
