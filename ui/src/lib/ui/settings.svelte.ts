// The state of the settings dialog: a draft of the preferences, whether it can be saved, and saving.
import type { Prefs } from "../backend/prefs";
import type { Renderer } from "../terminal/renderer";

/** The range of "History sessions shown per project"; the backend clamps to it too. */
export const HISTORY_MIN = 1;
export const HISTORY_MAX = 50;

/** A whole number within the range; a number field gives null while it is empty. */
export function validHistory(value: number | null): value is number {
  return Number.isInteger(value) && value! >= HISTORY_MIN && value! <= HISTORY_MAX;
}

export class SettingsForm {
  optionIsMeta = $state(true);
  renderer = $state<Renderer>("webgl");
  notifications = $state(true);
  /** The number field's value: null while it is empty. */
  history = $state<number | null>(null);
  /** A save is running. */
  busy = $state(false);

  /** What Save sends, or null while the number is not usable. */
  declare readonly value: Prefs | null;

  readonly #save: (next: Prefs) => Promise<boolean>;

  /** Starts from `initial`; `save` resolves to false when saving failed (its owner shows why). */
  constructor(initial: Readonly<Prefs>, save: (next: Prefs) => Promise<boolean>) {
    this.optionIsMeta = initial.optionIsMeta;
    this.renderer = initial.renderer;
    this.notifications = initial.notifications;
    this.history = initial.historyPerProject;
    this.#save = save;
    this.value = $derived(
      validHistory(this.history)
        ? {
            optionIsMeta: this.optionIsMeta,
            renderer: this.renderer,
            notifications: this.notifications,
            historyPerProject: this.history,
          }
        : null,
    );
  }

  /** Saves the draft; true when it was saved (the dialog then closes). Ignored while not ready or busy. */
  async submit(): Promise<boolean> {
    const next = this.value;
    if (next === null || this.busy) return false;
    this.busy = true;
    try {
      return await this.#save(next);
    } finally {
      this.busy = false;
    }
  }
}
