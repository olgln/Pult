//! The argument vectors Pult starts `claude` with. Pure, and never a shell string: resuming
//! needs a plain id, and a new conversation refuses every flag that would resume an old one.

use super::id::is_valid_id;

/// Arguments of `claude` that resume or name an existing conversation; never allowed in
/// [`new_session_argv`].
const RESUME_FLAGS: [&str; 3] = ["resume", "continue", "session-id"];

/// Short-flag letters for resume (`-r`) and continue (`-c`).
const RESUME_SHORT: [char; 2] = ['r', 'c'];

/// The argument vector that resumes a conversation: `claude --resume <id>`. `None` when the
/// id is not a plain id ([`is_valid_id`]).
pub fn start_argv(session_id: &str) -> Option<Vec<String>> {
    is_valid_id(session_id).then(|| {
        ["claude", "--resume", session_id]
            .map(String::from)
            .to_vec()
    })
}

/// The argument vector of a new conversation: `claude` plus `extra`. `None` when `extra`
/// would resume or continue an existing conversation (`--resume`, `--continue`,
/// `--session-id`, `-r`, `-c`, also as `--flag=value` or in a short-flag cluster).
pub fn new_session_argv(extra: &[String]) -> Option<Vec<String>> {
    if extra.iter().any(|arg| is_resume_flag(arg)) {
        return None;
    }
    let mut argv = vec!["claude".to_string()];
    argv.extend(extra.iter().cloned());
    Some(argv)
}

fn is_resume_flag(arg: &str) -> bool {
    if let Some(long) = arg.strip_prefix("--") {
        let name = long.split_once('=').map_or(long, |(name, _)| name);
        return RESUME_FLAGS.contains(&name);
    }
    arg.strip_prefix('-')
        .is_some_and(|short| short.chars().any(|c| RESUME_SHORT.contains(&c)))
}
