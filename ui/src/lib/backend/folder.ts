// The system folder picker (Tauri's dialog plugin), kept in one place so tests can mock it.
import { open } from "@tauri-apps/plugin-dialog";

/** Lets the user choose one folder; null when the picker is cancelled. */
export function pickFolder(): Promise<string | null> {
  return open({ directory: true, multiple: false, title: "Choose a folder" });
}
