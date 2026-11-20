//! The user's login-shell environment, for an app started from Finder or the Dock.
//!
//! launchd starts such an app with `PATH=/usr/bin:/bin:/usr/sbin:/sbin` and no `LANG`; a
//! tmux server the app starts, and every `claude` in it, would inherit that. So the app asks
//! the user's shell, run as an interactive login shell, for its `PATH` and `LANG` once at
//! start ([`recover`]) and sets what [`changes`] returns before any thread runs.
//!
//! The shell runs a constant script that prints both values between markers, so whatever
//! the rc files print around it is ignored ([`parse`]); no user data goes into the script.

mod shell;

use std::path::PathBuf;
use std::time::Duration;

pub use shell::{Failure, read};

/// Used for `LANG` when neither the login shell nor the app has a UTF-8 locale.
pub const FALLBACK_LANG: &str = "en_US.UTF-8";
/// The shell asked when `$SHELL` is not set (the macOS default).
pub const DEFAULT_SHELL: &str = "/bin/zsh";
/// How long the login shell may take before it is killed.
pub const TIMEOUT: Duration = Duration::from_secs(3);

const START: &str = "__PULT_ENV__";
const END: &str = "__PULT_END__";
/// The script the login shell runs: `PATH`, a tab, `LANG`, between the markers.
pub(crate) const SCRIPT: &str = r#"printf '\n__PULT_ENV__%s\t%s__PULT_END__\n' "$PATH" "$LANG""#;

/// `PATH` and `LANG` as the login shell has them; either may be empty.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LoginEnv {
    pub path: String,
    pub lang: String,
}

/// Whether a process with this parent was started by launchd (Finder, the Dock, `open`).
pub fn launched_by_launchd(parent_pid: u32) -> bool {
    parent_pid == 1
}

/// Whether a locale name such as `en_US.UTF-8` or `ru_RU.utf8` is a UTF-8 one.
pub fn is_utf8(lang: &str) -> bool {
    let lang = lang.to_ascii_lowercase();
    lang.contains("utf-8") || lang.contains("utf8")
}

/// The shell to ask: `$SHELL` when set and not empty, else [`DEFAULT_SHELL`].
pub fn shell_path(shell_var: Option<&str>) -> PathBuf {
    PathBuf::from(shell_var.filter(|s| !s.is_empty()).unwrap_or(DEFAULT_SHELL))
}

/// The values in the output of [`SCRIPT`]: the last marked line; `None` when the markers or
/// the tab are missing or a value spans lines.
pub fn parse(output: &str) -> Option<LoginEnv> {
    let start = output.rfind(START)? + START.len();
    let rest = &output[start..];
    let body = &rest[..rest.find(END)?];
    let (path, lang) = body.split_once('\t')?;
    if body.contains('\n') || lang.contains('\t') {
        return None;
    }
    Some(LoginEnv {
        path: path.to_string(),
        lang: lang.to_string(),
    })
}

/// The variables to set, each only when its value differs from the current one: `PATH` is
/// the login `PATH` when that is not empty (else the current one stays); `LANG` is the login
/// `LANG` when it is UTF-8, else a current UTF-8 `LANG`, else [`FALLBACK_LANG`].
pub fn changes(
    current_path: Option<&str>,
    current_lang: Option<&str>,
    login: Option<&LoginEnv>,
) -> Vec<(String, String)> {
    let mut out = Vec::new();
    if let Some(path) = login.map(|l| l.path.as_str()).filter(|p| !p.is_empty())
        && current_path != Some(path)
    {
        out.push(("PATH".to_string(), path.to_string()));
    }
    let lang = login
        .map(|l| l.lang.as_str())
        .filter(|l| is_utf8(l))
        .or(current_lang.filter(|l| is_utf8(l)))
        .unwrap_or(FALLBACK_LANG);
    if current_lang != Some(lang) {
        out.push(("LANG".to_string(), lang.to_string()));
    }
    out
}

/// Asks the shell named by `var("SHELL")` for its environment (within [`TIMEOUT`]), logs one
/// line about the result and returns the variables to set. `var` reads the current
/// environment, e.g. `|name| std::env::var(name).ok()`.
pub fn recover(var: impl Fn(&str) -> Option<String>) -> Vec<(String, String)> {
    let shell = shell_path(var("SHELL").as_deref());
    let login = read(&shell, TIMEOUT);
    let changes = changes(
        var("PATH").as_deref(),
        var("LANG").as_deref(),
        login.as_ref().ok(),
    );
    crate::log::log(describe(&shell.display().to_string(), &login, &changes));
    changes
}

/// The log line for [`recover`]: where the values came from and which names were set; the
/// `PATH` itself is not printed, only how many folders it has.
fn describe(
    shell: &str,
    login: &Result<LoginEnv, Failure>,
    changes: &[(String, String)],
) -> String {
    let source = match login {
        Ok(env) => format!(
            "environment from the login shell {shell} (PATH with {} folders, LANG {:?})",
            env.path.split(':').filter(|d| !d.is_empty()).count(),
            env.lang
        ),
        Err(why) => format!("environment not taken from the login shell {shell}: {why}"),
    };
    let names: Vec<&str> = changes.iter().map(|(name, _)| name.as_str()).collect();
    let set = if names.is_empty() {
        "nothing".to_string()
    } else {
        names.join(", ")
    };
    format!("{source}; set {set}")
}

#[cfg(test)]
mod tests;
