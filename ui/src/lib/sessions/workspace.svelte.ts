// The window's sessions: the live list and the opener wired together, explicit and automatic selections, and the "New session" dialog with its start.
import { untrack } from "svelte";
import { newSession, type Opened } from "../backend/sessions";
import { SessionList } from "./list/list.svelte";
import { recentFolders, type Folder } from "./new/folders";
import { SessionOpener } from "./open/opener.svelte";

export type NewSession = (cwd: string, extra: string[]) => Promise<Opened>;

export class Workspace {
  /** Opens on the session that has waited longest, once the first list arrives. */
  readonly list: SessionList;
  /** Opens the selected session once per selection; automatic selections open only what runs in tmux. */
  readonly opener: SessionOpener;
  /** The "New session" dialog is open. */
  creating = $state(false);
  /** The folders the dialog offers. */
  declare readonly folders: Folder[];

  readonly #create: NewSession;

  /**
   * Create it while a component initialises: its effects follow the selection for the
   * component's lifetime. Call `list.start()` once the window mounts.
   */
  constructor(list = new SessionList(), opener = new SessionOpener(), create: NewSession = newSession) {
    this.list = list;
    this.opener = opener;
    this.#create = create;
    this.folders = $derived(recentFolders(this.list.sessions));

    // Automatic selections (the first list, a fallback) and list refreshes of the selected row.
    $effect(() => {
      const selected = this.list.selected;
      untrack(() => this.opener.select(selected, false));
    });

    // The new session's row is selected once it appears in the list, running in its tmux session.
    $effect(() => {
      const id = this.opener.newRow(this.list.sessions);
      if (id !== null) untrack(() => this.list.select(id));
    });
  }

  /** A click or Enter on a row: always opens it. */
  choose(id: string): void {
    this.list.select(id);
    this.opener.select(this.list.selected, true);
  }

  /**
   * Starts a session from the dialog. On attach the dialog closes and the new terminal is
   * shown with nothing selected; otherwise resolves to the backend's answer for the dialog.
   */
  async start(cwd: string, extra: string[]): Promise<string | null> {
    const opened = await this.#create(cwd, extra);
    if (opened.result !== "attach") return opened.message;
    this.creating = false;
    this.list.deselect();
    this.opener.showNew(opened.tmuxSession);
    return null;
  }
}
