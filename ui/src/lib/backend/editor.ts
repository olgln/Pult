// Editor calls into the Rust side: `open_in_editor`.
import { invoke } from "@tauri-apps/api/core";

/**
 * What `open_in_editor` did: VS Code was opened on the session's folder, and `copied` is
 * the command put on the clipboard to attach from VS Code's terminal (e.g. `pult attach 3`),
 * or null when there is nothing to attach to from another terminal.
 */
export interface EditorHandoff {
  copied: string | null;
}

/**
 * Asks the backend to open session `id`'s folder in VS Code. Rejects with a message when
 * that could not be done (e.g. the project folder is not known).
 */
export function openInEditor(id: string): Promise<EditorHandoff> {
  return invoke<EditorHandoff>("open_in_editor", { id });
}
