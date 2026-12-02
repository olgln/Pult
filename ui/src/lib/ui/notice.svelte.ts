// The short notice in the selected session's header: what the last action did, or why it failed; it belongs to one session and clears itself after a while.

/** Runs `run` after `ms`; the returned function cancels it. */
export type Schedule = (run: () => void, ms: number) => () => void;

/** A line for the header of session `id`; `error` when the action failed. */
export interface Notice {
  id: string;
  text: string;
  error: boolean;
}

/** How long a notice stays. */
export const NOTICE_MS = 6000;

/** `setTimeout` as a `Schedule`. */
export const timeout: Schedule = (run, ms) => {
  const timer = setTimeout(run, ms);
  return () => clearTimeout(timer);
};

export class HeaderNotice {
  /** The notice of the selected session, if any; it clears itself after `NOTICE_MS`. */
  shown = $state.raw<Notice | null>(null);

  readonly #schedule: Schedule;
  #selected: string | null = null;
  #cancel: (() => void) | null = null;

  constructor(schedule: Schedule = timeout) {
    this.#schedule = schedule;
  }

  /** The selection is now `id`: a notice of another session goes, and later ones for it are not shown. */
  select(id: string | null): void {
    this.#selected = id;
    if (this.shown !== null && this.shown.id !== id) this.#set(null);
  }

  /** Shows `notice` in place of the current one, unless its session is no longer selected. */
  show(notice: Notice): void {
    if (notice.id === this.#selected) this.#set(notice);
  }

  #set(notice: Notice | null): void {
    this.#cancel?.();
    this.#cancel = null;
    this.shown = notice;
    if (notice !== null) {
      this.#cancel = this.#schedule(() => {
        this.#cancel = null;
        this.shown = null;
      }, NOTICE_MS);
    }
  }
}
