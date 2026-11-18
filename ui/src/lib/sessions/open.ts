// Opening a session through the Rust side (`session_open`): it attaches, starts or refuses; the UI only shows the answer.
import { invoke } from "@tauri-apps/api/core";

/**
 * What `session_open` decided:
 * - `attach`: the terminal attaches to `tmuxSession` (`started` when the backend just
 *   started it there);
 * - `elsewhere`: it runs where Pult cannot show it; `message` says where;
 * - `unknown`: Pult could not tell whether it runs, so nothing was started; `message` says so.
 */
export type Opened =
  | { result: "attach"; tmuxSession: string; started: boolean }
  | { result: "elsewhere"; message: string }
  | { result: "unknown"; message: string };

/**
 * Asks the backend to open session `id`. The backend alone decides whether the session
 * may be started and never starts a second copy. Rejects only on an internal failure.
 */
export function openSession(id: string): Promise<Opened> {
  return invoke<Opened>("session_open", { id });
}
