// Which session stays selected when a new session list arrives.
import { longestWaiting } from "./grouping";
import type { Session } from "../model/session";

/**
 * The selection after the list changes. The first list selects the session that has
 * waited longest, if any. Later lists keep the selection by id; when the selected session
 * is gone, the longest waiting one takes its place, or nothing. No selection stays none.
 */
export function nextSelection(
  selectedId: string | null,
  sessions: readonly Session[],
  firstList: boolean,
): string | null {
  const fallback = () => longestWaiting(sessions)?.id ?? null;
  if (firstList) return fallback();
  if (selectedId === null) return null;
  return sessions.some((s) => s.id === selectedId) ? selectedId : fallback();
}
