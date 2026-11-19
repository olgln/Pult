// The list as the sidebar shows it: the archive (a running archived session stays listed), current sessions or history too, search, grouping and the history limit applied; the one order ⌘1 … ⌘9 follow.
import { isCurrent } from "./current";
import { sidebarSections } from "./grouping";
import { limitHistory } from "./history";
import { filterSessions } from "./search";
import { runState, type Session } from "../model/session";

/** How many rows have a ⌘-digit shortcut (⌘1 … ⌘9). */
export const ROW_SHORTCUTS = 9;

export interface VisibleGroup {
  project: string;
  /** How many sessions the group has in the mode shown (current only, or history too; while searching, every match). */
  count: number;
  /** The rows on screen, in order. */
  rows: Session[];
  /**
   * How many rows the history limit hides while the group is collapsed; 0 when it hides
   * none or while searching (then the group has no "Show all" button).
   */
  limitHides: number;
  /** "Show all" was pressed. */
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
  /** Never hidden by the history limit. */
  selectedId: string | null;
  /** The projects whose "Show all" is pressed. */
  expanded: ReadonlySet<string>;
  /** Archived sessions are listed (and searched) too; otherwise stopped archived ones are left out entirely. */
  showArchived: boolean;
  /** History sessions are listed too (the "History" toggle); otherwise only current ones, and archived ones while those are shown. */
  showHistory: boolean;
  /** History sessions a collapsed project group shows; `HISTORY_LIMIT` when not given. */
  historyLimit?: number;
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
 * Whether a listed session is in the mode shown: a current one always; a history one while
 * history is shown, or while archived ones are shown if it is archived (each toggle shows its own).
 */
function inMode(session: Session, options: ViewOptions): boolean {
  return isCurrent(session) || options.showHistory || (options.showArchived && session.archived);
}

export function visibleList(sessions: readonly Session[], options: ViewOptions): VisibleList {
  const searching = options.query.trim() !== "";
  const listed = listedSessions(sessions, options.showArchived);
  const shown = searching ? listed : listed.filter((s) => inMode(s, options));
  const sections = sidebarSections(filterSessions(shown, options.query));
  let start = sections.needsYou.length;
  const projects = sections.projects.map(({ project, sessions: all }) => {
    const cut = limitHistory(all, options.selectedId, options.historyLimit);
    const limitHides = searching ? 0 : cut.hidden;
    const expanded = options.expanded.has(project);
    const rows = limitHides > 0 && !expanded ? cut.shown : all;
    const group = { project, count: all.length, rows, limitHides, expanded, start };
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
