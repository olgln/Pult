//! The startup-window guard. A `claude` started a moment ago is not in the registry yet, so
//! its row still says "not running". Every owned session started to resume a conversation
//! carries that id in [`RESUME_OPTION`]; such a session is attached to instead of starting a
//! second copy, unless a live row shows that its pane has moved on to another conversation.
//!
//! [`RESUME_OPTION`]: crate::tmux::RESUME_OPTION

use crate::sessions::{Session, SessionLiveness};
use crate::tmux::{SessionName, Tmux, TmuxError};

/// The owned session started to resume `id` whose pane has not moved on to another
/// conversation (no live row of another id in it), if there is one.
pub(super) fn just_started(
    tmux: &Tmux,
    id: &str,
    rows: &[Session],
) -> Result<Option<SessionName>, TmuxError> {
    let tags = tmux.resume_tags()?;
    Ok(tags
        .into_iter()
        .find(|tag| tag.session_id == id && !moved_on(&tag.session, id, rows))
        .map(|tag| tag.session))
}

/// Whether a live row of another conversation runs in `session`.
fn moved_on(session: &SessionName, id: &str, rows: &[Session]) -> bool {
    rows.iter().any(|row| {
        row.id != id
            && row.liveness == SessionLiveness::Alive
            && row.tmux_session.as_deref() == Some(session.as_str())
    })
}
