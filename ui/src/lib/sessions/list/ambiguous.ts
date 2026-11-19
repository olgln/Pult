// Which sessions share their title with another session of the same project, so a row needs its detail line to be told apart.
import type { Session } from "../model/session";

/** The ids of the sessions whose project has another session with the very same title. */
export function ambiguousTitles(sessions: readonly Session[]): ReadonlySet<string> {
  const byName = new Map<string, string[]>();
  for (const session of sessions) {
    const key = JSON.stringify([session.project, session.title]);
    const ids = byName.get(key);
    if (ids) ids.push(session.id);
    else byName.set(key, [session.id]);
  }
  return new Set([...byName.values()].filter((ids) => ids.length > 1).flat());
}
