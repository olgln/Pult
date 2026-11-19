// The user's preferences as reactive state: the defaults until they are loaded (and when loading fails), saving, and why the last save failed.
import { DEFAULT_PREFS, getPrefs, setPrefs, type Prefs } from "../backend/prefs";
import { errorText } from "./errors";

/** The backend calls; tests pass fakes. */
export interface PrefsApi {
  get: () => Promise<Prefs>;
  set: (prefs: Prefs) => Promise<Prefs>;
}

export class Preferences {
  /** What the window follows; replaced as a whole, never mutated. */
  current = $state.raw<Readonly<Prefs>>(DEFAULT_PREFS);
  /** Why the last save failed; null once one succeeds or the error is dismissed. */
  error = $state<string | null>(null);

  readonly #api: PrefsApi;

  constructor(api: PrefsApi = { get: getPrefs, set: setPrefs }) {
    this.#api = api;
  }

  /** Loads the saved preferences once, at startup; on a failure the defaults stay. */
  async load(): Promise<void> {
    try {
      this.current = await this.#api.get();
    } catch {
      // No backend (a plain browser) or an unreadable file: the defaults are usable.
    }
  }

  /** Saves `next` and adopts what the backend saved; false (with `error` set) when it failed. */
  async save(next: Prefs): Promise<boolean> {
    this.error = null;
    try {
      this.current = await this.#api.set({ ...next });
      return true;
    } catch (error) {
      // The backend's message says what happened ("Cannot save the settings: …").
      this.error = errorText(error);
      return false;
    }
  }

  /** Forgets the last failure, e.g. when the dialog opens again. */
  dismissError(): void {
    this.error = null;
  }
}
