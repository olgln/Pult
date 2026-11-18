// Filters the session list by the text in the search field.
import { shownBranch, type Session } from "./sessions/session";

/**
 * Sessions whose title, project or shown branch contain every word of `query`
 * (case-insensitive). An empty query keeps every session.
 */
export function filterSessions(sessions: readonly Session[], query: string): Session[] {
  const words = query.toLowerCase().split(/\s+/).filter(Boolean);
  if (words.length === 0) return [...sessions];
  return sessions.filter((s) => {
    const haystack = [s.title, s.project, shownBranch(s) ?? ""].join(" ").toLowerCase();
    return words.every((word) => haystack.includes(word));
  });
}
