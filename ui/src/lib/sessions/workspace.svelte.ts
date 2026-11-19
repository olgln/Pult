// The window's sessions: the live list and the sidebar's view of it, the opener, "Open in VS Code", rename, archive and remove with their header notice, explicit and automatic selections, the session shortcuts, the "New session" and settings dialogs, the preferences, seen turns and "needs you" notifications.
import { untrack } from "svelte";
import { notify, type Notify } from "../backend/notify";
import { archiveSession, markSeen, newSession, type Opened } from "../backend/sessions";
import { errorText } from "../ui/errors";
import { HeaderNotice } from "../ui/notice.svelte";
import { Preferences } from "../ui/prefs.svelte";
import type { Shortcut } from "../ui/shortcuts";
import { archiveAction, type Archive } from "./labels/archive";
import { TitleRenamer, type Rename } from "./labels/rename.svelte";
import { SessionRemover, type Remove } from "./labels/remover.svelte";
import { alertText, newlyWaiting } from "./list/alerts";
import { nextForYou } from "./list/grouping";
import { SessionList } from "./list/list.svelte";
import { seenKey, sessionToMark } from "./list/seen";
import { ListView } from "./list/view.svelte";
import { isListed } from "./list/visible";
import type { Session } from "./model/session";
import { recentFolders, type Folder } from "./new/folders";
import { EditorOpener, type OpenInEditor } from "./open/editor";
import { SessionOpener } from "./open/opener.svelte";

export type NewSession = (cwd: string, extra: string[]) => Promise<Opened>;
export type MarkSeen = (id: string) => Promise<void>;

/** What the workspace is built from; tests replace the backend calls here. */
export interface WorkspaceParts {
  list: SessionList;
  opener: SessionOpener;
  create: NewSession;
  seen: MarkSeen;
  alert: Notify;
  openInEditor: OpenInEditor;
  rename: Rename;
  archive: Archive;
  remove: Remove;
  prefs: Preferences;
}

export class Workspace {
  /** The user's settings: the history limit and notifications follow them at once. */
  readonly prefs: Preferences;
  /** Opens on the session that has waited longest, once the first list arrives. */
  readonly list: SessionList;
  /** The search, the expanded groups and the rows as the sidebar shows them. */
  readonly view: ListView;
  /** Opens the selected session once per selection; automatic selections open only what runs in tmux. */
  readonly opener: SessionOpener;
  /** What the last header action did, or why it failed; only the selected session's. */
  readonly notice: HeaderNotice;
  /** "Open in VS Code" for the selected session. */
  readonly editor: EditorOpener;
  /** The title field in the header of the selected session. */
  readonly renamer: TitleRenamer;
  /** "Remove" (and its confirming click) in the header of a background-job session. */
  readonly remover: SessionRemover;
  /** The "New session" dialog is open. */
  creating = $state(false);
  /** The settings dialog is open. */
  settings = $state(false);
  /** The folders the dialog offers. */
  declare readonly folders: Folder[];
  /** The window has focus; follows the window's `focus` and `blur` events. */
  focused = $state(document.hasFocus());

  readonly #create: NewSession;
  readonly #markSeen: MarkSeen;
  readonly #notify: Notify;
  readonly #archive: Archive;
  /** The last finished turn reported as seen (`seenKey`), so it is reported once. */
  #seen: string | null = null;
  /** The list the alerts last compared against; null until the first list. */
  #previous: readonly Session[] | null = null;

  /**
   * Create it while a component initialises: its effects follow the selection, the focus and
   * the list for the component's lifetime. Call `connect()` once the window mounts.
   */
  constructor(parts: Partial<WorkspaceParts> = {}) {
    this.prefs = parts.prefs ?? new Preferences();
    this.list = parts.list ?? new SessionList();
    this.view = new ListView(this.list, () => this.prefs.current.historyPerProject);
    this.opener = parts.opener ?? new SessionOpener();
    this.notice = new HeaderNotice();
    this.editor = new EditorOpener(this.notice, parts.openInEditor);
    this.renamer = new TitleRenamer(this.notice, parts.rename);
    this.remover = new SessionRemover(this.notice, parts.remove);
    this.#create = parts.create ?? newSession;
    this.#markSeen = parts.seen ?? markSeen;
    this.#notify = parts.alert ?? notify;
    this.#archive = parts.archive ?? archiveSession;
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

    // A notice belongs to the session it was made for; a title field and a confirm close with another selection.
    $effect(() => {
      const id = this.list.selectedId;
      untrack(() => {
        this.notice.select(id);
        this.renamer.cancel();
        this.remover.disarm();
      });
    });

    // A session hidden in the archive does not stay selected: archiving it empties the pane.
    $effect(() => {
      const selected = this.list.selected;
      const hidden = selected !== null && !isListed(selected, this.view.showArchived);
      if (hidden) untrack(() => this.list.deselect());
    });

    // The new session's row is selected once it appears in the list, running in its tmux session.
    $effect(() => {
      const id = this.opener.newRow(this.list.sessions);
      if (id !== null) untrack(() => this.list.select(id));
    });
  }

  /** Subscribes to the list and loads the preferences; call once, when the window mounts. */
  connect(): void {
    this.list.start();
    void this.prefs.load();
  }

  /** Reports a finished turn once; a failure forgets it, so the next change retries. */
  #markOnce(id: string, key: string): void {
    if (key === this.#seen) return;
    this.#seen = key;
    this.#markSeen(id).catch(() => {
      if (this.#seen === key) this.#seen = null;
    });
  }

  /** Notifies, unless notifications are off or the user is already looking at the session. */
  #alert(session: Session): void {
    if (!this.prefs.current.notifications) return;
    if (this.focused && session.id === this.list.selectedId) return;
    const { title, body } = alertText(session);
    void this.#notify(title, body);
  }

  /** A click or Enter on a row: always opens it. */
  choose(id: string): void {
    this.list.select(id);
    this.opener.select(this.list.selected, true);
  }

  /** A dialog is open; the rest of the window is inert. */
  get dialogOpen(): boolean {
    return this.creating || this.settings;
  }

  /** Window shortcuts do nothing while a dialog is open or a title is being edited. */
  get shortcutsPaused(): boolean {
    return this.dialogOpen || this.renamer.editing !== null;
  }

  /** ⌘, and the sidebar's "Settings": opens the dialog without the last save's failure. */
  openSettings(): void {
    this.prefs.dismissError();
    this.settings = true;
  }

  /**
   * ⌘N opens the "New session" dialog, ⌘, the settings; ⌘1 … ⌘9 open the row at that place
   * in the sidebar's order, ⌘0 the listed session that waits longest (`nextForYou`); nothing
   * happens without such a row. ⌘K (`search`) belongs to the sidebar.
   */
  shortcut(shortcut: Exclude<Shortcut, { kind: "search" }>): void {
    if (shortcut.kind === "new") {
      this.creating = true;
      return;
    }
    if (shortcut.kind === "settings") {
      this.openSettings();
      return;
    }
    const target =
      shortcut.kind === "row" ? this.view.order[shortcut.index] : nextForYou(this.view.listed);
    if (target) this.choose(target.id);
  }

  /** "Open in VS Code" in the header of the selected session. */
  openInEditor(): void {
    const id = this.list.selectedId;
    if (id !== null) void this.editor.run(id);
  }

  /** "Archive" / "Unarchive" in the header of the selected session (see `toggleArchiveOf`). */
  async toggleArchive(): Promise<void> {
    const id = this.list.selectedId;
    if (id !== null) await this.toggleArchiveOf(id);
  }

  /**
   * "Archive" / "Unarchive" of session `id`, from the header or its row, without selecting it;
   * ignored while it may not be archived or is unlisted. A failure goes to the header notice.
   */
  async toggleArchiveOf(id: string): Promise<void> {
    const session = this.list.sessions.find((s) => s.id === id);
    if (session === undefined || archiveAction(session).blocked !== null) return;
    try {
      await this.#archive(session.id, !session.archived);
    } catch (error) {
      this.notice.show({ id: session.id, text: errorText(error), error: true });
    }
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
