// Which sessions are current (the default list) and which are history (behind a project's "History" button).
import { runState, type Session } from "../model/session";

/**
 * A session is current while it runs or Pult cannot tell (`runState` is `live` or
 * `unknown`), or while Claude Code has a background-job record for it; every other
 * session is history.
 */
export function isCurrent(session: Session): boolean {
  return runState(session) !== "stopped" || session.job !== null;
}

/** How many sessions a project's "History" button reveals: the history ones that are not archived. */
export function historyCount(sessions: readonly Session[]): number {
  return sessions.filter((s) => !s.archived && !isCurrent(s)).length;
}
