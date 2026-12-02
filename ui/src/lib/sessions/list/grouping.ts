// Orders the session list: the "Needs you" block on top, then one group per project; which session wants the user next.
import { runState, waitsForYou, type RunState, type Session } from "../model/session";

export interface ProjectGroup {
  project: string;
  sessions: Session[];
}

export interface SidebarSections {
  /** Sessions waiting for the user, longest waiting first. */
  needsYou: Session[];
  /** Every other session, grouped by project. */
  projects: ProjectGroup[];
}

const byName = (a: string, b: string) =>
  a.localeCompare(b, "en", { sensitivity: "base", numeric: true });

/** Sessions that wait for the user, the longest waiting first. */
export function needsYou(sessions: readonly Session[]): Session[] {
  return sessions.filter(waitsForYou).sort((a, b) => a.since - b.since);
}

const TIERS: Record<RunState, number> = { live: 0, unknown: 1, stopped: 2 };

/**
 * Order inside a project, chosen so that live lamps keep their place while statuses
 * change: live sessions first, by title; then sessions whose liveness is unknown, by
 * title; then sessions that are not running, the most recently active first.
 */
export function compareInProject(a: Session, b: Session): number {
  const tierA = runState(a);
  const tierB = runState(b);
  if (tierA !== tierB) return TIERS[tierA] - TIERS[tierB];
  if (tierA !== "stopped") return byName(a.title, b.title) || byName(a.id, b.id);
  return b.since - a.since || byName(a.id, b.id);
}

/** Sessions that do not wait for the user, grouped by project, projects by name. */
export function projectGroups(sessions: readonly Session[]): ProjectGroup[] {
  const groups = new Map<string, Session[]>();
  for (const session of sessions) {
    if (waitsForYou(session)) continue;
    const list = groups.get(session.project) ?? [];
    list.push(session);
    groups.set(session.project, list);
  }
  return [...groups.entries()]
    .sort(([a], [b]) => byName(a, b))
    .map(([project, list]) => ({ project, sessions: list.sort(compareInProject) }));
}

export function sidebarSections(sessions: readonly Session[]): SidebarSections {
  return { needsYou: needsYou(sessions), projects: projectGroups(sessions) };
}

/** The session the window opens on: the one that has waited longest, if any. */
export function longestWaiting(sessions: readonly Session[]): Session | null {
  return needsYou(sessions)[0] ?? null;
}

/**
 * Where ⌘0 jumps: the session that has waited longest; when none waits, the live session
 * whose unseen finished turn (`done`) is the oldest; otherwise none.
 */
export function nextForYou(sessions: readonly Session[]): Session | null {
  const done = sessions
    .filter((s) => s.status === "done" && runState(s) === "live")
    .sort((a, b) => a.since - b.since);
  return longestWaiting(sessions) ?? done[0] ?? null;
}
