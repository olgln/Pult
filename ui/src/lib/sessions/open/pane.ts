// What the main pane shows for the selected session (a terminal, opening, a message, a failure, or an "Open session" offer), and its note.
import { runState, type Session } from "../model/session";
import { placeNote } from "../model/tags";

/**
 * - `none`: nothing selected;
 * - `idle`: selected automatically and not running in tmux: not opened until asked;
 * - `opening`: waiting for `session_open`;
 * - `terminal`: attached to `tmuxSession`;
 * - `new`: attached to `tmuxSession`, a session just started from "New session" that is not
 *   in the list yet (nothing is selected meanwhile);
 * - `message`: the backend did not attach (`elsewhere` or `unknown`) and says why;
 * - `failed`: `session_open` failed.
 */
export type Pane =
  | { kind: "none" }
  | { kind: "idle"; id: string }
  | { kind: "opening"; id: string }
  | { kind: "terminal"; id: string; tmuxSession: string }
  | { kind: "new"; tmuxSession: string }
  | { kind: "message"; id: string; text: string }
  | { kind: "failed"; id: string; message: string };

export const NO_PANE: Pane = { kind: "none" };

/** The note in place of a terminal. */
export interface PaneNote {
  text: string;
  /** A second, quieter line (the project folder). */
  detail: string | null;
  /** `status` and `alert` are announced; null for plain text. */
  role: "status" | "alert" | null;
  /** `warn` stands out (amber). */
  tone: "quiet" | "warn";
  /** The label of the button that opens the session, if any. */
  action: string | null;
}

/** Why an automatically selected session was not opened. */
export function idleText(session: Session): string {
  const note = placeNote(session);
  if (note) return note;
  return runState(session) === "stopped" ? "Not running." : "Not open in this window.";
}

/** Null when the pane shows a terminal, or nothing at all. */
export function paneNote(pane: Pane, session: Session): PaneNote | null {
  switch (pane.kind) {
    case "none":
    case "terminal":
    case "new":
      return null;
    case "idle":
      return {
        text: idleText(session),
        detail: session.cwd,
        role: null,
        tone: "quiet",
        action: "Open session",
      };
    case "opening":
      return { text: "Opening…", detail: null, role: "status", tone: "quiet", action: null };
    case "message":
      return { text: pane.text, detail: null, role: "status", tone: "warn", action: null };
    case "failed":
      return {
        text: `Could not open the session: ${pane.message}`,
        detail: null,
        role: "alert",
        tone: "warn",
        action: "Try again",
      };
  }
}
