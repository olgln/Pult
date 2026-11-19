// The sidebar's view of the live list as reactive state: the search text, the expanded groups, whether archived sessions are shown, the history limit, the visible rows and their order.
import { HISTORY_LIMIT } from "./history";
import type { Session } from "../model/session";
import { listedSessions, visibleList, visibleOrder, type VisibleList } from "./visible";

/** What the view reads: the live list and its selection (a `SessionList`). */
export interface ListSource {
  readonly sessions: readonly Session[];
  readonly selectedId: string | null;
}

export class ListView {
  /** The text in the search field. */
  query = $state("");
  /** The projects whose "Show all" is pressed. */
  expanded = $state.raw<ReadonlySet<string>>(new Set());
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

  readonly #source: ListSource;

  /**
   * `historyLimit` is read on every change: the stopped sessions a collapsed project group
   * shows (the "Stopped sessions shown per project" setting), so a new value applies at once.
   */
  constructor(source: ListSource, historyLimit: () => number = () => HISTORY_LIMIT) {
    this.#source = source;
    this.listed = $derived(listedSessions(this.#source.sessions, this.showArchived));
    this.visible = $derived(
      visibleList(this.#source.sessions, {
        query: this.query,
        selectedId: this.#source.selectedId,
        expanded: this.expanded,
        showArchived: this.showArchived,
        historyLimit: historyLimit(),
      }),
    );
    this.order = $derived(visibleOrder(this.visible));
    this.archived = $derived(this.#source.sessions.filter((s) => s.archived).length);
  }

  get selectedId(): string | null {
    return this.#source.selectedId;
  }

  /** What the list says in place of rows when it shows none; null while it shows some. */
  get emptyNote(): string | null {
    if (this.order.length > 0) return null;
    if (this.#source.sessions.length === 0) return "No sessions yet.";
    if (this.query.trim() !== "") return "No sessions match the search.";
    return "Every session is archived.";
  }

  /** The quiet toggle below the list: "Archived (N)" / "Hide archived"; null without any. */
  get archiveToggle(): string | null {
    if (this.archived === 0) return null;
    return this.showArchived ? "Hide archived" : `Archived (${this.archived})`;
  }

  /** "Show all" / "Show fewer" of a project group. */
  toggle(project: string): void {
    const next = new Set(this.expanded);
    if (!next.delete(project)) next.add(project);
    this.expanded = next;
  }

  /** "Archived (N)" / "Hide archived". */
  toggleArchived(): void {
    this.showArchived = !this.showArchived;
  }
}
