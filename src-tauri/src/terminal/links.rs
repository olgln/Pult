//! Opening links from the terminal in the default browser: only `http` and `https`, only
//! well-formed URLs, through `/usr/bin/open` with an argument vector (no shell).

use std::process::{Command, Stdio};

use pult_core::log::log;

/// The macOS opener.
pub const OPENER: &str = "/usr/bin/open";
/// Longer URLs are refused.
pub const MAX_URL_LEN: usize = 4096;

/// Why a link was not opened.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LinkError {
    /// Not an `http`/`https` URL with a host, or contains spaces or control characters.
    NotAllowed(String),
    /// The opener could not be run or failed.
    Open(String),
}

impl std::fmt::Display for LinkError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            LinkError::NotAllowed(url) => write!(f, "not an http(s) link: {url:?}"),
            LinkError::Open(e) => write!(f, "could not open the link: {e}"),
        }
    }
}

impl std::error::Error for LinkError {}

/// Accepts `http://host…` and `https://host…` with printable ASCII only (terminal links
/// are already percent-encoded or plain ASCII; anything else is refused, not guessed at).
pub fn validate(url: &str) -> Result<&str, LinkError> {
    let refuse = || LinkError::NotAllowed(url.chars().take(200).collect());
    if url.len() > MAX_URL_LEN || !url.bytes().all(|b| b.is_ascii_graphic()) {
        return Err(refuse());
    }
    let lower = url.to_ascii_lowercase();
    let rest = lower
        .strip_prefix("https://")
        .or_else(|| lower.strip_prefix("http://"))
        .ok_or_else(refuse)?;
    let host = rest.split(['/', '?', '#']).next().unwrap_or_default();
    // A host is required; `user@` parts are refused, they only serve to disguise a host.
    if host.is_empty() || host.contains('@') || host.starts_with(':') {
        return Err(refuse());
    }
    Ok(url)
}

/// Validates `url` and hands it to `opener` as its only argument.
pub fn open_with(opener: &str, url: &str) -> Result<(), LinkError> {
    let url = validate(url)?;
    let status = Command::new(opener)
        .arg(url)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .map_err(|e| LinkError::Open(e.to_string()))?;
    if status.success() {
        Ok(())
    } else {
        Err(LinkError::Open(format!("{opener} exited with {status}")))
    }
}

/// Opens `url` in the default browser. A refusal or failure is logged and comes back as a
/// message for the UI.
pub fn open_in_browser(url: &str) -> Result<(), String> {
    open_with(OPENER, url).map_err(|e| {
        log(format!("link: {e}"));
        e.to_string()
    })
}
