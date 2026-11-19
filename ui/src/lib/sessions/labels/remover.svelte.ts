// Removes a background-job session through `session_remove` after a second click: which session waits for the confirming click, and what came of it (in the header notice).
import { removeSession } from "../../backend/sessions";
import { errorText } from "../../ui/errors";
import { timeout, type HeaderNotice, type Schedule } from "../../ui/notice.svelte";
import type { Session } from "../model/session";
import { removeAction } from "./remove";

export type Remove = (id: string) => Promise<string>;

/** How long the button waits for the confirming click. */
export const CONFIRM_MS = 4000;

export class SessionRemover {
  /** The session whose "Remove" was clicked once and waits for "Confirm remove", or null. */
  armed = $state<string | null>(null);

  readonly #notice: HeaderNotice;
  readonly #remove: Remove;
  readonly #schedule: Schedule;
  #cancel: (() => void) | null = null;
  #running = false;

  constructor(notice: HeaderNotice, remove: Remove = removeSession, schedule: Schedule = timeout) {
    this.#notice = notice;
    this.#remove = remove;
    this.#schedule = schedule;
  }

  /**
   * A click on "Remove" of `session`: the first asks for a second one within `CONFIRM_MS`,
   * the second removes it. Ignored without a session, while it may not be removed, or while
   * a removal runs. The backend sends the changed list; the result goes to the header notice.
   */
  async click(session: Session | null): Promise<void> {
    if (session === null || this.#running) return;
    const action = removeAction(session);
    if (action === null || action.blocked !== null) return;
    if (this.armed !== session.id) {
      this.#arm(session.id);
      return;
    }
    this.disarm();
    this.#running = true;
    try {
      this.#notice.show({ id: session.id, text: await this.#remove(session.id), error: false });
    } catch (error) {
      this.#notice.show({ id: session.id, text: errorText(error), error: true });
    }
    this.#running = false;
  }

  /** Time ran out or the selection changed: the button is "Remove" again. */
  disarm(): void {
    this.#cancel?.();
    this.#cancel = null;
    this.armed = null;
  }

  #arm(id: string): void {
    this.disarm();
    this.armed = id;
    this.#cancel = this.#schedule(() => {
      this.#cancel = null;
      this.armed = null;
    }, CONFIRM_MS);
  }
}
