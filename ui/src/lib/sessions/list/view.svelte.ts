// The sidebar's view of the live list as reactive state: the search text, the projects whose history is shown, the folded project folders (kept across restarts), whether archived sessions are shown, the visible rows and their order, the same-titled sessions.
import { ambiguousTitles } from "./ambiguous";
import { loadCollapsed, saveCollapsed } from "./collapsed";
import type { Session } from "../model/session";
import { listedSessions, visibleList, visibleOrder, type VisibleList } from "./visible";

/** What the view reads: the live list and its selection (a `SessionList`). */
export interface ListSource {
  readonly sessions: readonly Session[];
  readonly selectedId: string | null;
}

/** A copy of `set` with `item` removed if it was there, added otherwise. */
function toggled(set: ReadonlySet<string>, item: string): Set<string> {
  const next = new Set(set);
  if (!next.delete(item)) next.add(item);
  return next;
}

export class ListView {
  /** The text in the search field. */
  query = $state("");
  /** The projects whose "History" button is pressed; none on launch, not kept. */
  expanded = $state.raw<ReadonlySet<string>>(new Set());
  /** The projects whose folder is folded; kept across restarts. */
  collapsed = $state.raw<ReadonlySet<string>>(loadCollapsed());
  /** Archived sessions are listed too. */
  showArchived = $state(false);
  /** The sessions the list is made of, before the search; ⌘0 picks from them. */
  declare readonly listed: Session[];
  /** What the sidebar renders. */
  declare readonly visible: VisibleList;
  /** The rows on screen, top to bottom; ⌘1 … ⌘9 pick from it. */
  declare readonly order: Session[];
  /** How many sessions are archived, shown or not. */
  declare readonly archived: number;
  /** The sessions that share their title with another one of their project, in the whole list. */
  declare readonly ambiguous: ReadonlySet<string>;

  readonly #source: ListSource;

  constructor(source: ListSource) {
    this.#source = source;
    this.listed = $derived(listedSessions(this.#source.sessions, this.showArchived));
    this.visible = $derived(
      visibleList(this.#source.sessions, {
        query: this.query,
        selectedId: this.#source.selectedId,
        expanded: this.expanded,
        collapsed: this.collapsed,
        showArchived: this.showArchived,
      }),
    );
    this.order = $derived(visibleOrder(this.visible));
    this.archived = $derived(this.#source.sessions.filter((s) => s.archived).length);
    this.ambiguous = $derived(ambiguousTitles(this.#source.sessions));
  }

  get selectedId(): string | null {
    return this.#source.selectedId;
  }

  /** What the list says when it shows nothing at all; null while it shows a row or a group. */
  get emptyNote(): string | null {
    if (this.order.length > 0 || this.visible.projects.length > 0) return null;
    if (this.#source.sessions.length === 0) return "No sessions yet.";
    if (this.query.trim() !== "") return "No sessions match the search.";
    // Listed, yet nothing shown: every listed session is in a project with nothing current.
    if (this.listed.length > 0) return "No current sessions.";
    return "Every session is archived.";
  }

  /** The quiet toggle below the list: "Archived (N)" / "Hide archived"; null without any. */
  get archiveToggle(): string | null {
    if (this.archived === 0) return null;
    return this.showArchived ? "Hide archived" : `Archived (${this.archived})`;
  }

  /** A project's "History (N)" / "Hide history". */
  toggle(project: string): void {
    this.expanded = toggled(this.expanded, project);
  }

  /** A project folder's heading: folds or opens it, and remembers that. */
  toggleCollapsed(project: string): void {
    this.collapsed = toggled(this.collapsed, project);
    saveCollapsed(this.collapsed);
  }

  /** "Archived (N)" / "Hide archived". */
  toggleArchived(): void {
    this.showArchived = !this.showArchived;
  }
}
