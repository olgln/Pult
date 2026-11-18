//! Links: only well-formed `http`/`https` URLs reach the opener.

use super::super::links::{LinkError, MAX_URL_LEN, open_with, validate};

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
