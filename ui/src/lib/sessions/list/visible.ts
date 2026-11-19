// The list as the sidebar shows it: the archive (a running archived session stays listed), each project's folder (folded or open) with its current sessions or its history too, projects with nothing current left out, search and grouping applied; the one order ⌘1 … ⌘9 follow.
import { historyCount, isCurrent } from "./current";
import { sidebarSections } from "./grouping";
import { filterSessions } from "./search";
import { runState, type Session } from "../model/session";

/** How many rows have a ⌘-digit shortcut (⌘1 … ⌘9). */
export const ROW_SHORTCUTS = 9;

export interface VisibleGroup {
  project: string;
  /** How many current sessions the group has (see `isCurrent`; while searching, the current matches): its heading's count. */
  count: number;
  /** The rows on screen, in order. */
  rows: Session[];
  /**
   * How many history sessions (not archived) the group's "History" button reveals; 0 when
   * it has none, while searching or while the folder is folded (then it has no such button).
   */
  history: number;
  /** The group's "History" button is pressed. */
  expanded: boolean;
  /**
   * The project's folder is shown folded: only its heading, plus the selected session if it
   * is one of its own. Never while searching, whatever `ViewOptions.collapsed` says.
   */
  collapsed: boolean;
  /** The position of the group's first row in `visibleOrder`. */
  start: number;
}

export interface VisibleList {
  /** The "Needs you" block, the longest waiting first; it starts the order. */
  needsYou: Session[];
  projects: VisibleGroup[];
}

export interface ViewOptions {
  /** The text in the search field; while it has words, every match is shown, history included. */
  query: string;
  /** Never hidden, even as a history session of a collapsed group. */
  selectedId: string | null;
  /** The projects whose "History" button is pressed. */
  expanded: ReadonlySet<string>;
  /** The projects whose folder is folded; shown open while searching. */
  collapsed: ReadonlySet<string>;
  /** Archived sessions are listed (and searched) too; otherwise stopped archived ones are left out entirely. */
  showArchived: boolean;
}

/**
 * Whether `session` is in the list: an archived session only while archived ones are shown,
 * or while it runs again (not stopped), so a live session is never hidden.
 */
export function isListed(session: Session, showArchived: boolean): boolean {
  return showArchived || !session.archived || runState(session) !== "stopped";
}

/** The sessions the list is made of, before the search (see `isListed`). */
export function listedSessions(sessions: readonly Session[], showArchived: boolean): Session[] {
  return sessions.filter((s) => isListed(s, showArchived));
}

/**
 * A project with no current session and no archived row on screen: left out of the list
 * except while searching, or for its selected session.
 */
function isInactive(sessions: readonly Session[]): boolean {
  return !sessions.some((s) => isCurrent(s) || s.archived);
}

/**
 * The rows of a group whose history is hidden: its current sessions, the archived ones
 * (listed only while "Archived" is on, which shows them) and the selected one, so it never
 * vanishes.
 */
function withoutHistory(sessions: readonly Session[], selectedId: string | null): Session[] {
  return sessions.filter((s) => isCurrent(s) || s.archived || s.id === selectedId);
}

export function visibleList(sessions: readonly Session[], options: ViewOptions): VisibleList {
  const searching = options.query.trim() !== "";
  const listed = listedSessions(sessions, options.showArchived);
  const sections = sidebarSections(filterSessions(listed, options.query));
  let start = sections.needsYou.length;
  const projects: VisibleGroup[] = [];
  for (const { project, sessions: all } of sections.projects) {
    // An inactive project shows up only for its selected session, like a folded one.
    const hidden = !searching && isInactive(all);
    const selected = all.filter((s) => s.id === options.selectedId);
    if (hidden && selected.length === 0) continue;
    const collapsed = !searching && options.collapsed.has(project);
    const history = searching || collapsed || hidden ? 0 : historyCount(all);
    const expanded = options.expanded.has(project);
    let rows = all;
    if (collapsed || hidden) rows = selected;
    else if (history > 0 && !expanded) rows = withoutHistory(all, options.selectedId);
    const count = all.filter(isCurrent).length;
    projects.push({ project, count, rows, history, expanded, collapsed, start });
    start += rows.length;
  }
  return { needsYou: sections.needsYou, projects };
}

/** Every row on screen, top to bottom: the "Needs you" block, then the groups. */
export function visibleOrder(list: VisibleList): Session[] {
  return [...list.needsYou, ...list.projects.flatMap((g) => g.rows)];
}

/** The ⌘-digit of the row at `position` in `visibleOrder` (1 for the first); null past the 9th. */
export function rowDigit(position: number): number | null {
  return position < ROW_SHORTCUTS ? position + 1 : null;
}
