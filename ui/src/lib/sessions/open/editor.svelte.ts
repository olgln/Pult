// Opens a session's folder in VS Code through `open_in_editor` and keeps a short notice for the header: what was copied, or why it failed.
import { openInEditor, type EditorHandoff } from "../../backend/editor";
import { errorText } from "../../ui/errors";

export type OpenInEditor = (id: string) => Promise<EditorHandoff>;
/** Runs `run` after `ms`; the returned function cancels it. */
export type Schedule = (run: () => void, ms: number) => () => void;

/** A line for the header of session `id`; `error` when the editor could not be opened. */
export interface EditorNotice {
  id: string;
  text: string;
  error: boolean;
}

/** How long a notice stays. */
export const NOTICE_MS = 6000;

/** What the header says after VS Code was opened. */
export function handoffText({ copied }: EditorHandoff): string {
  if (copied === null) return "Opened in VS Code.";
  return `Opened in VS Code. Copied: ${copied} — paste it in the VS Code terminal.`;
}

const timeout: Schedule = (run, ms) => {
  const timer = setTimeout(run, ms);
  return () => clearTimeout(timer);
};

export class EditorOpener {
  /** The notice of the selected session, if any; it clears itself after `NOTICE_MS`. */
  notice = $state.raw<EditorNotice | null>(null);

  readonly #open: OpenInEditor;
  readonly #schedule: Schedule;
  #selected: string | null = null;
  #running = false;
  #cancel: (() => void) | null = null;

  constructor(open: OpenInEditor = openInEditor, schedule: Schedule = timeout) {
    this.#open = open;
    this.#schedule = schedule;
  }

  /** The selection is now `id`: a notice of another session goes, and later ones for it are not shown. */
  select(id: string | null): void {
    this.#selected = id;
    if (this.notice !== null && this.notice.id !== id) this.#show(null);
  }

  /** Opens session `id` in VS Code; ignored while an earlier call is still running. */
  async run(id: string): Promise<void> {
    if (this.#running) return;
    this.#running = true;
    let notice: EditorNotice;
    try {
      notice = { id, text: handoffText(await this.#open(id)), error: false };
    } catch (error) {
      notice = { id, text: errorText(error), error: true };
    }
    this.#running = false;
    if (id === this.#selected) this.#show(notice);
  }

  #show(notice: EditorNotice | null): void {
    this.#cancel?.();
    this.#cancel = null;
    this.notice = notice;
    if (notice !== null) {
      this.#cancel = this.#schedule(() => {
        this.#cancel = null;
        this.notice = null;
      }, NOTICE_MS);
    }
  }
}
