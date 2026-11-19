//! The command a user types in another terminal to get a session (`pult attach …`), e.g. for
//! "Open in VS Code". Pure, no I/O. Every hint reads back with [`AttachTarget::parse`].

use super::target::AttachTarget;
use crate::sessions::{Place, ProcessKind, Session};
use crate::tmux::OWNED_PREFIX;

/// `pult attach <n>` for a session live in the owned tmux session `pult-<n>`, otherwise
/// `pult attach <session-id>`; `None` for a session in a plain terminal or a background job
/// (they cannot be opened here) and for an id that is not plain.
pub fn attach_hint(session: &Session) -> Option<String> {
    let background = session.kind == Some(ProcessKind::Background);
    let word = match session.place {
        Some(Place::Terminal | Place::Background) => None,
        _ if background => None,
        Some(Place::Pult) => owned_number(session).or_else(|| conversation(session)),
        Some(Place::External) | None => conversation(session),
    }?;
    Some(format!("pult attach {word}"))
}

/// `<n>` when the session's tmux session is `pult-<n>` and `<n>` reads back as that session.
fn owned_number(session: &Session) -> Option<&str> {
    let number = session
        .tmux_session
        .as_deref()?
        .strip_prefix(OWNED_PREFIX)?;
    matches!(AttachTarget::parse(number), Ok(AttachTarget::Owned(_))).then_some(number)
}

/// The id when it reads back as a conversation target.
fn conversation(session: &Session) -> Option<&str> {
    let id = session.id.as_str();
    let target = AttachTarget::parse(id);
    (target == Ok(AttachTarget::Conversation(id.to_string()))).then_some(id)
}
