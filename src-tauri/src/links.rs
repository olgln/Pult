//! Opening links from the terminal in the default browser: only `http` and `https`, only
//! well-formed URLs, through `/usr/bin/open` with an argument vector (no shell).

use std::process::{Command, Stdio};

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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_web_links() {
        for url in [
            "https://example.com",
            "http://example.com/path?q=1#frag",
            "HTTPS://Example.com/A",
            "https://example.com:8443/x",
            "http://127.0.0.1:1420/",
            "https://example.com/%D0%BF",
        ] {
            assert_eq!(validate(url), Ok(url), "{url}");
        }
    }

    #[test]
    fn refuses_everything_else() {
        let long = format!("https://example.com/{}", "a".repeat(MAX_URL_LEN));
        for url in [
            "",
            "file:///etc/passwd",
            "javascript:alert(1)",
            "ftp://example.com",
            "https://",
            "https:///path",
            "https://:80/",
            "https://user@evil.example/",
            "https://example.com/a b",
            "https://example.com/\n",
            "https://пример.рф",
            "example.com",
            "-a Calculator",
            &long,
        ] {
            assert!(
                matches!(validate(url), Err(LinkError::NotAllowed(_))),
                "{url:?}"
            );
        }
    }

    #[test]
    fn refusals_quote_a_short_prefix() {
        let long = format!("ftp://{}", "a".repeat(500));
        let shown: String = long.chars().take(200).collect();
        assert_eq!(validate(&long), Err(LinkError::NotAllowed(shown)));
        assert_eq!(
            LinkError::NotAllowed("x".into()).to_string(),
            "not an http(s) link: \"x\""
        );
        assert_eq!(
            LinkError::Open("boom".into()).to_string(),
            "could not open the link: boom"
        );
    }

    #[test]
    fn runs_the_opener_only_for_valid_links() {
        assert_eq!(open_with("/usr/bin/true", "https://example.com"), Ok(()));
        assert!(matches!(
            open_with("/usr/bin/false", "https://example.com"),
            Err(LinkError::Open(_))
        ));
        assert!(matches!(
            open_with("/nonexistent/open", "https://example.com"),
            Err(LinkError::Open(_))
        ));
        // Refused before anything runs: `false` would have failed differently.
        assert!(matches!(
            open_with("/usr/bin/false", "file:///"),
            Err(LinkError::NotAllowed(_))
        ));
    }
}
