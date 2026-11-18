//! The development session of step 2: one fixed tmux session that the terminal pane shows
//! for every selected row, until step 4 attaches the selected session instead.

use std::path::Path;

use crate::tmux::{SessionName, Tmux, TmuxError};

/// The name of the development session. An owned session (prefix and option), so it is
/// never confused with the user's own sessions.
pub const DEV_SESSION: &str = "pult-dev";

/// Makes sure the development session exists (a login shell in `cwd`) and returns its
/// name. An existing session is left exactly as it is.
pub fn ensure_dev_session(tmux: &Tmux, cwd: &Path) -> Result<SessionName, TmuxError> {
    let name = SessionName::new(DEV_SESSION)?;
    if tmux.has_session(&name)? {
        return Ok(name);
    }
    create_or_join(tmux, name, cwd)
}

/// Creates the session; when that fails because someone created it a moment ago, uses
/// theirs.
fn create_or_join(tmux: &Tmux, name: SessionName, cwd: &Path) -> Result<SessionName, TmuxError> {
    match tmux.create_owned_session(&name, cwd, &[]) {
        Ok(()) => Ok(name),
        Err(e) => {
            if tmux.has_session(&name)? {
                Ok(name)
            } else {
                Err(e)
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::PrivateServer;

    #[test]
    fn the_dev_session_is_owned_by_name() {
        let name = SessionName::new(DEV_SESSION).unwrap();
        assert!(name.as_str().starts_with(crate::tmux::OWNED_PREFIX));
    }

    #[test]
    fn creates_the_session_once_and_reuses_it() {
        let server = PrivateServer::start();
        let tmux = server.tmux();
        let dir = server.dir();
        let name = ensure_dev_session(tmux, dir).unwrap();
        assert_eq!(name.as_str(), DEV_SESSION);
        let sessions = tmux.list_sessions().unwrap();
        assert_eq!(sessions.len(), 1);
        assert!(sessions[0].is_owned());
        // A second call leaves the running session alone.
        assert_eq!(ensure_dev_session(tmux, dir).unwrap(), name);
        assert_eq!(tmux.list_sessions().unwrap(), sessions);
    }

    #[test]
    fn joins_a_session_created_in_the_meantime() {
        let server = PrivateServer::start();
        let tmux = server.tmux();
        let name = SessionName::new(DEV_SESSION).unwrap();
        tmux.create_owned_session(&name, server.dir(), &["sleep".into(), "600".into()])
            .unwrap();
        // has-session said "no" a moment ago; creating now fails as a duplicate.
        assert_eq!(create_or_join(tmux, name.clone(), server.dir()), Ok(name));
    }

    #[test]
    fn reports_a_failure_when_no_session_appears() {
        let tmux = Tmux::new("/usr/bin/false");
        assert!(matches!(
            ensure_dev_session(&tmux, Path::new("/")),
            Err(TmuxError::Failed { .. })
        ));
        let missing = Tmux::new("/nonexistent/tmux");
        assert!(matches!(
            ensure_dev_session(&missing, Path::new("/")),
            Err(TmuxError::Spawn(_))
        ));
    }
}
