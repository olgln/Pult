//! Guards on `tauri.conf.json` and the capabilities: no network, no updater, minimal
//! permissions.

use serde_json::Value;

fn load(relative: &str) -> Value {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(relative);
    let text = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{relative}: {e}"));
    serde_json::from_str(&text).unwrap_or_else(|e| panic!("{relative}: {e}"))
}

fn config() -> Value {
    load("tauri.conf.json")
}

fn csp(name: &str) -> String {
    config()["app"]["security"][name]
        .as_str()
        .unwrap_or_else(|| panic!("app.security.{name} must be a string"))
        .to_string()
}

/// Every source expression of a CSP string, across all directives.
fn sources(policy: &str) -> Vec<String> {
    policy
        .split(';')
        .flat_map(|directive| directive.split_whitespace().skip(1))
        .map(str::to_string)
        .collect()
}

/// Sources that are allowed in the production CSP.
fn is_local_source(source: &str) -> bool {
    matches!(source, "'self'" | "'none'" | "'unsafe-inline'")
}

/// Every string anywhere in a JSON value.
fn strings(value: &Value, out: &mut Vec<String>) {
    match value {
        Value::String(s) => out.push(s.clone()),
        Value::Array(items) => items.iter().for_each(|v| strings(v, out)),
        Value::Object(map) => map.values().for_each(|v| strings(v, out)),
        _ => {}
    }
}

#[test]
fn csp_has_no_remote_origins() {
    let policy = csp("csp");
    assert!(policy.contains("default-src 'self'"), "{policy}");
    for source in sources(&policy) {
        assert!(is_local_source(&source), "non-local CSP source: {source}");
    }
}

#[test]
fn dev_csp_allows_only_the_local_dev_server() {
    let policy = csp("devCsp");
    assert!(policy.contains("default-src 'self'"), "{policy}");
    for source in sources(&policy) {
        assert!(
            is_local_source(&source) || source == "ws://localhost:1420",
            "non-local dev CSP source: {source}"
        );
    }
}

/// The source list of one directive, or `None` when the policy does not have it.
fn directive(policy: &str, name: &str) -> Option<Vec<String>> {
    policy.split(';').find_map(|d| {
        let mut parts = d.split_whitespace();
        (parts.next() == Some(name)).then(|| parts.map(str::to_string).collect())
    })
}

/// Directives that `default-src` does not cover, or that must be closed completely.
const CLOSED_DIRECTIVES: [&str; 3] = ["object-src", "base-uri", "form-action"];

#[test]
fn csp_closes_plugins_base_and_forms() {
    for name in ["csp", "devCsp"] {
        let policy = csp(name);
        for closed in CLOSED_DIRECTIVES {
            assert_eq!(
                directive(&policy, closed),
                Some(vec!["'none'".to_string()]),
                "{name}: {closed}"
            );
        }
    }
}

/// xterm.js creates `<style>` elements (scrollbar, and the DOM renderer's cell sizes and
/// colours) and sets `style` attributes, so styles need `'unsafe-inline'`; nothing else does.
/// Scripts stay `'self'` only (no inline code, no eval).
#[test]
fn production_csp_allows_inline_styles_only() {
    let policy = csp("csp");
    assert_eq!(
        directive(&policy, "style-src"),
        Some(vec!["'self'".to_string(), "'unsafe-inline'".to_string()]),
        "{policy}"
    );
    assert_eq!(policy.matches("unsafe").count(), 1, "{policy}");
    assert_eq!(directive(&policy, "script-src"), None, "{policy}");
    assert!(!policy.contains("unsafe-eval"), "{policy}");
}

/// Tauri adds a nonce to `style-src` when the page has inline `<style>` tags, and a nonce
/// makes browsers ignore `'unsafe-inline'`, which would break xterm.js's styles again.
#[test]
fn index_html_has_no_inline_styles_or_scripts() {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../ui/index.html");
    let html = std::fs::read_to_string(path).unwrap();
    assert!(!html.contains("<style"), "inline <style> in index.html");
    assert!(
        !html.contains("style="),
        "inline style attribute in index.html"
    );
    assert_eq!(html.matches("<script").count(), 1);
    assert!(html.contains(r#"<script type="module" src="/src/main.ts"></script>"#));
}

/// `freezePrototype` (`Object.freeze(Object.prototype)`) is off on purpose: xterm.js 6 and
/// its WebGL addon assign `toString` on a namespace object while loading (VS Code's
/// `KeyCodeUtils`), which throws when the prototype is frozen and stops the whole UI.
#[test]
fn freeze_prototype_is_off_for_xterm() {
    assert_eq!(
        config()["app"]["security"]["freezePrototype"],
        Value::Bool(false)
    );
}

#[test]
fn directive_helper_finds_one_directive() {
    let policy = "default-src 'self'; object-src 'none'";
    assert_eq!(
        directive(policy, "object-src"),
        Some(vec!["'none'".to_string()])
    );
    assert_eq!(
        directive(policy, "default-src"),
        Some(vec!["'self'".to_string()])
    );
    assert_eq!(directive(policy, "img-src"), None);
}

#[test]
fn csp_helpers_classify_sources() {
    assert_eq!(
        sources("default-src 'self'; img-src 'self' https://example.com"),
        ["'self'", "'self'", "https://example.com"]
    );
    assert!(is_local_source("'self'"));
    assert!(!is_local_source("https://example.com"));
    assert!(!is_local_source("*"));
    assert!(!is_local_source("data:"));
}

#[test]
fn no_updater_is_configured() {
    let conf = config();
    assert!(
        conf["plugins"]["updater"].is_null(),
        "updater plugin configured"
    );
    assert_ne!(conf["bundle"]["createUpdaterArtifacts"], Value::Bool(true));
    let text = conf.to_string().to_lowercase();
    assert!(
        !text.contains("updater"),
        "updater mentioned in tauri.conf.json"
    );
}

/// URLs that may appear in the config: the local Vite dev server only.
fn is_allowed_url(token: &str) -> bool {
    let has_scheme = token.contains("://");
    !has_scheme || token == "http://localhost:1420" || token == "ws://localhost:1420"
}

#[test]
fn no_remote_urls_in_config() {
    let mut all = Vec::new();
    strings(&config(), &mut all);
    let tokens = all
        .iter()
        .flat_map(|s| s.split(|c: char| c.is_whitespace() || c == ';'))
        .filter(|t| !t.is_empty());
    for token in tokens {
        assert!(is_allowed_url(token), "remote URL in config: {token}");
    }
}

#[test]
fn url_helper_rejects_remote_urls() {
    assert!(is_allowed_url("../dist"));
    assert!(is_allowed_url("http://localhost:1420"));
    assert!(!is_allowed_url("https://example.com"));
    assert!(!is_allowed_url("http://localhost:8000"));
}

#[test]
fn window_size_and_title_bar_are_fixed() {
    let conf = config();
    assert_eq!(conf["productName"], "Pult");
    assert_eq!(conf["identifier"], "app.pult.desktop");
    let windows = conf["app"]["windows"].as_array().expect("windows");
    assert_eq!(windows.len(), 1);
    let w = &windows[0];
    assert_eq!(w["width"], 1200);
    assert_eq!(w["height"], 780);
    assert_eq!(w["titleBarStyle"], "Overlay");
    assert_eq!(w["hiddenTitle"], true);
    // The window buttons sit centred in the UI's 52 px title strip.
    assert_eq!(
        w["trafficLightPosition"],
        serde_json::json!({ "x": 18, "y": 19 })
    );
    assert_eq!(conf["bundle"]["targets"], serde_json::json!(["app"]));
}

#[test]
fn capabilities_are_minimal() {
    let cap = load("capabilities/default.json");
    assert_eq!(cap["windows"], serde_json::json!(["main"]));
    let permissions: Vec<&str> = cap["permissions"]
        .as_array()
        .expect("permissions")
        .iter()
        .map(|p| p.as_str().expect("plain permission identifiers only"))
        .collect();
    assert_eq!(
        permissions,
        [
            "core:window:allow-start-dragging",
            "core:window:allow-internal-toggle-maximize",
            "notification:default",
            "dialog:allow-open",
        ]
    );
}
