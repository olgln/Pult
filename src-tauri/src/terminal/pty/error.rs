//! What can go wrong with a PTY, worded for the UI.

/// What went wrong with a PTY.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PtyError {
    EmptyCommand,
    InvalidSize {
        cols: u16,
        rows: u16,
    },
    Open(String),
    Spawn(String),
    Resize(String),
    /// The PTY was closed or its child has exited.
    Closed,
}

impl std::fmt::Display for PtyError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            PtyError::EmptyCommand => write!(f, "no command to run"),
            PtyError::InvalidSize { cols, rows } => {
                write!(f, "invalid terminal size {cols}x{rows}")
            }
            PtyError::Open(e) => write!(f, "could not open a PTY: {e}"),
            PtyError::Spawn(e) => write!(f, "could not start the command: {e}"),
            PtyError::Resize(e) => write!(f, "could not resize the PTY: {e}"),
            PtyError::Closed => write!(f, "the terminal is closed"),
        }
    }
}

impl std::error::Error for PtyError {}
