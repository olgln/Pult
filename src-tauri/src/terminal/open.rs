//! Opening a terminal on an existing tmux session: the attach command, a PTY in the table
//! of open terminals, and one log line either way.

use pult_core::log::log;

use super::Terminals;
use super::attach::Attach;
use super::pty::{PtyEvent, TermSize};

/// Attaches a new terminal of `size` to the tmux session `tmux_session`, its output going
/// to `sink`, and returns its id. Errors are messages for the UI.
pub fn open_terminal(
    attach: &Attach,
    terminals: &Terminals,
    tmux_session: &str,
    size: TermSize,
    sink: impl FnMut(PtyEvent) + Send + 'static,
) -> Result<u32, String> {
    let opened = attach
        .spawn_spec(tmux_session)
        .and_then(|spec| terminals.open(&spec, size, sink).map_err(|e| e.to_string()));
    match opened {
        Ok(id) => {
            log(format!(
                "terminal {id}: attached to {tmux_session} at {size}"
            ));
            Ok(id)
        }
        Err(e) => {
            log(format!("terminal: open of {tmux_session:?} failed: {e}"));
            Err(e)
        }
    }
}
