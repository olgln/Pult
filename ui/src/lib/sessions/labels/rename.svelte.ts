// Renames a session in the header through `session_rename`: which title is being edited, what is saved, and why saving failed (in the header notice).
import { renameSession } from "../../backend/sessions";
import { errorText } from "../../ui/errors";
import type { HeaderNotice } from "../../ui/notice.svelte";
import type { Session } from "../model/session";

export type Rename = (id: string, title: string) => Promise<void>;

/** The longest title the field takes; the backend keeps no more. */
export const MAX_TITLE_CHARS = 120;

/**
 * The title to send for the typed `value`: trimmed, `""` to restore the automatic title;
 * null when it is the `current` title, so nothing is sent.
 */
export function titleToSave(value: string, current: string): string | null {
  const title = value.trim();
  return title === current ? null : title;
}

export class TitleRenamer {
  /** The session whose title is being edited, or null. */
  editing = $state<string | null>(null);

  readonly #notice: HeaderNotice;
  readonly #rename: Rename;

  constructor(notice: HeaderNotice, rename: Rename = renameSession) {
    this.#notice = notice;
    this.#rename = rename;
  }

  /** "Rename" or a double click on the title of session `id`. */
  start(id: string): void {
    this.editing = id;
  }

  /** Esc, leaving the field, or another selection: nothing is saved. */
  cancel(): void {
    this.editing = null;
  }

  /**
   * Enter in the field of `session`: closes it and sends the new title, if it changed. The
   * backend then sends the renamed list; a failure goes to the header notice.
   */
  async save(session: Pick<Session, "id" | "title">, value: string): Promise<void> {
    if (this.editing !== session.id) return;
    this.editing = null;
    const title = titleToSave(value, session.title);
    if (title === null) return;
    try {
      await this.#rename(session.id, title);
    } catch (error) {
      this.#notice.show({ id: session.id, text: errorText(error), error: true });
    }
  }
}
