// When a finished turn counts as seen: the selected session is `done` while the window has focus.
import type { Session } from "../model/session";

/** The id of the session to report as seen, or null when there is none. */
export function sessionToMark(selected: Session | null, focused: boolean): string | null {
  return selected !== null && focused && selected.status === "done" ? selected.id : null;
}

/** Identifies one finished turn, so it is reported once: the same id and `since`. */
export function seenKey(session: Session): string {
  return `${session.id}:${session.since}`;
}
