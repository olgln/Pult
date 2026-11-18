// Which terminal the main pane shows for the selected session.
import { placeNote, type Session } from "../sessions/session";

/**
 * Step 2: every session that can be opened here shows the same development tmux session
 * (`pult-dev`, chosen on the Rust side in `src-tauri/src/attach.rs`). Sessions that run
 * elsewhere show a note instead (null). Step 4 returns the selected session's own target.
 */
export type TerminalTarget = "dev-session";

export function terminalTarget(session: Session): TerminalTarget | null {
  return placeNote(session) === null ? "dev-session" : null;
}
