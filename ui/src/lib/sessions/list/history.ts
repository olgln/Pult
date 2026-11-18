// The history limit: a project group shows its live sessions and only its latest stopped ones.
import { runState, type Session } from "../model/session";

/** Stopped sessions a collapsed project group shows. */
export const HISTORY_LIMIT = 5;

export interface LimitedGroup {
  /** The rows to show, in the given order. */
  shown: Session[];
  /** How many rows the limit hides. */
  hidden: number;
}

/**
 * Keeps every session that is not stopped and the `limit` most recent stopped ones (plus
 * the selected session, so it never vanishes from the list). Order is kept.
 */
export function limitHistory(
  sessions: readonly Session[],
  selectedId: string | null,
  limit = HISTORY_LIMIT,
): LimitedGroup {
  const recent = new Set(
    sessions
      .filter((s) => runState(s) === "stopped")
      .sort((a, b) => b.since - a.since)
      .slice(0, limit),
  );
  const shown = sessions.filter(
    (s) => runState(s) !== "stopped" || recent.has(s) || s.id === selectedId,
  );
  return { shown, hidden: sessions.length - shown.length };
}
