// Preference calls into the Rust side: `prefs_get` and `prefs_set`, with the preference type and its defaults.
import { invoke } from "@tauri-apps/api/core";
import type { Renderer } from "../terminal/renderer";

/** The user's preferences, as the backend stores them. */
export interface Prefs {
  /** Option is Meta in the terminal (Option+key sends ESC + key). */
  optionIsMeta: boolean;
  /** The renderer a new terminal tries first. */
  renderer: Renderer;
  /** A macOS notification when a session starts waiting. */
  notifications: boolean;
  /** Stopped sessions a collapsed project group shows, 1 … 50. */
  historyPerProject: number;
}

/** What the backend uses when nothing is saved; also the UI's value until they are loaded. */
export const DEFAULT_PREFS: Readonly<Prefs> = Object.freeze({
  optionIsMeta: true,
  renderer: "webgl",
  notifications: true,
  historyPerProject: 5,
});

/** The saved preferences (the defaults when none are saved). */
export function getPrefs(): Promise<Prefs> {
  return invoke<Prefs>("prefs_get");
}

/**
 * Saves `prefs` and resolves to what was saved, normalised by the backend. Rejects with a
 * message when they could not be saved.
 */
export function setPrefs(prefs: Prefs): Promise<Prefs> {
  return invoke<Prefs>("prefs_set", { prefs });
}
