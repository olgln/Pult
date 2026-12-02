// The state of the settings dialog: a draft of the preferences and saving it.
import type { Prefs } from "../backend/prefs";
import type { Renderer } from "../terminal/renderer";

export class SettingsForm {
  optionIsMeta = $state(true);
  renderer = $state<Renderer>("webgl");
  notifications = $state(true);
  /** A save is running. */
  busy = $state(false);

  /** What Save sends. */
  declare readonly value: Prefs;

  readonly #save: (next: Prefs) => Promise<boolean>;

  /** Starts from `initial`; `save` resolves to false when saving failed (its owner shows why). */
  constructor(initial: Readonly<Prefs>, save: (next: Prefs) => Promise<boolean>) {
    this.optionIsMeta = initial.optionIsMeta;
    this.renderer = initial.renderer;
    this.notifications = initial.notifications;
    this.#save = save;
    this.value = $derived({
      optionIsMeta: this.optionIsMeta,
      renderer: this.renderer,
      notifications: this.notifications,
    });
  }

  /** Saves the draft; true when it was saved (the dialog then closes). Ignored while busy. */
  async submit(): Promise<boolean> {
    if (this.busy) return false;
    this.busy = true;
    try {
      return await this.#save(this.value);
    } finally {
      this.busy = false;
    }
  }
}
