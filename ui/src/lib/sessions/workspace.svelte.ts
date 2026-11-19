// The window's sessions: the live list, the opener and "Open in VS Code" wired together, explicit and automatic selections, the "New session" dialog with its start, seen turns and "needs you" notifications.
import { untrack } from "svelte";
import { notify, type Notify } from "../backend/notify";
import { markSeen, newSession, type Opened } from "../backend/sessions";
import { alertText, newlyWaiting } from "./list/alerts";
import { SessionList } from "./list/list.svelte";
import { seenKey, sessionToMark } from "./list/seen";
import type { Session } from "./model/session";
import { recentFolders, type Folder } from "./new/folders";
import { EditorOpener } from "./open/editor.svelte";
import { SessionOpener } from "./open/opener.svelte";

export type NewSession = (cwd: string, extra: string[]) => Promise<Opened>;
export type MarkSeen = (id: string) => Promise<void>;

export class Workspace {
  /** Opens on the session that has waited longest, once the first list arrives. */
  readonly list: SessionList;
  /** Opens the selected session once per selection; automatic selections open only what runs in tmux. */
  readonly opener: SessionOpener;
  /** "Open in VS Code" for the selected session, with its notice. */
  readonly editor: EditorOpener;
  /** The "New session" dialog is open. */
  creating = $state(false);
  /** The folders the dialog offers. */
  declare readonly folders: Folder[];
  /** The window has focus; follows the window's `focus` and `blur` events. */
  focused = $state(document.hasFocus());

  readonly #create: NewSession;
  readonly #markSeen: MarkSeen;
  readonly #notify: Notify;
  /** The last finished turn reported as seen (`seenKey`), so it is reported once. */
  #seen: string | null = null;
  /** The list the alerts last compared against; null until the first list. */
  #previous: readonly Session[] | null = null;

  /**
   * Create it while a component initialises: its effects follow the selection, the window
   * focus and the list for the component's lifetime. Call `list.start()` once the window mounts.
   */
  constructor(
    list = new SessionList(),
    opener = new SessionOpener(),
    create: NewSession = newSession,
    seen: MarkSeen = markSeen,
    alert: Notify = notify,
    editor = new EditorOpener(),
  ) {
    this.list = list;
    this.opener = opener;
    this.editor = editor;
    this.#create = create;
    this.#markSeen = seen;
    this.#notify = alert;
    this.folders = $derived(recentFolders(this.list.sessions));

    $effect(() => {
      const onFocus = () => (this.focused = true);
      const onBlur = () => (this.focused = false);
      window.addEventListener("focus", onFocus);
      window.addEventListener("blur", onBlur);
      return () => {
        window.removeEventListener("focus", onFocus);
        window.removeEventListener("blur", onBlur);
      };
    });

    // A finished turn is seen once it is selected while the window has focus.
    $effect(() => {
      const selected = this.list.selected;
      const id = sessionToMark(selected, this.focused);
      if (id !== null) untrack(() => this.#markOnce(id, seenKey(selected!)));
    });

    // Every list after the first: a notification for each session that starts waiting.
    $effect(() => {
      const sessions = this.list.sessions;
      if (this.list.state !== "ready") return;
      const waiting = newlyWaiting(this.#previous, sessions);
      this.#previous = sessions;
      untrack(() => waiting.forEach((session) => this.#alert(session)));
    });

    // Automatic selections (the first list, a fallback) and list refreshes of the selected row.
    $effect(() => {
      const selected = this.list.selected;
      untrack(() => this.opener.select(selected, false));
    });

    // An editor notice belongs to the session it was made for.
    $effect(() => {
      const id = this.list.selectedId;
      untrack(() => this.editor.select(id));
    });

    // The new session's row is selected once it appears in the list, running in its tmux session.
    $effect(() => {
      const id = this.opener.newRow(this.list.sessions);
      if (id !== null) untrack(() => this.list.select(id));
    });
  }

  /** Reports a finished turn once; a failure forgets it, so the next change retries. */
  #markOnce(id: string, key: string): void {
    if (key === this.#seen) return;
    this.#seen = key;
    this.#markSeen(id).catch(() => {
      if (this.#seen === key) this.#seen = null;
    });
  }

  /** Notifies, unless the user is already looking at the session. */
  #alert(session: Session): void {
    if (this.focused && session.id === this.list.selectedId) return;
    const { title, body } = alertText(session);
    void this.#notify(title, body);
  }

  /** A click or Enter on a row: always opens it. */
  choose(id: string): void {
    this.list.select(id);
    this.opener.select(this.list.selected, true);
  }

  /** "Open in VS Code" in the header of the selected session. */
  openInEditor(): void {
    const id = this.list.selectedId;
    if (id !== null) void this.editor.run(id);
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
