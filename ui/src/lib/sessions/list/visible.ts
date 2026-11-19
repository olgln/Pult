// The list as the sidebar shows it: the archive (a running archived session stays listed), each project's current sessions or its history too, search and grouping applied; the one order ⌘1 … ⌘9 follow.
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
   * it has none or while searching (then the group has no such button).
   */
  history: number;
  /** The group's "History" button is pressed. */
  expanded: boolean;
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
 * The rows of a collapsed group: its current sessions, the archived ones (listed only while
 * "Archived" is on, which shows them) and the selected one, so it never vanishes.
 */
function collapsedRows(sessions: readonly Session[], selectedId: string | null): Session[] {
  return sessions.filter((s) => isCurrent(s) || s.archived || s.id === selectedId);
}

export function visibleList(sessions: readonly Session[], options: ViewOptions): VisibleList {
  const searching = options.query.trim() !== "";
  const listed = listedSessions(sessions, options.showArchived);
  const sections = sidebarSections(filterSessions(listed, options.query));
  let start = sections.needsYou.length;
  const projects = sections.projects.map(({ project, sessions: all }) => {
    const history = searching ? 0 : historyCount(all);
    const expanded = options.expanded.has(project);
    const rows = history > 0 && !expanded ? collapsedRows(all, options.selectedId) : all;
    const count = all.filter(isCurrent).length;
    const group = { project, count, rows, history, expanded, start };
    start += rows.length;
    return group;
  });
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
