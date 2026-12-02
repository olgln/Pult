// Session calls into the Rust side: the `watch_sessions` list stream, `session_open`, `session_new`, `session_seen`, `session_rename`, `session_archive` and `session_remove`.
import { Channel, invoke } from "@tauri-apps/api/core";
import type { Session } from "../sessions/model/session";

/**
 * Subscribes to the session list. The backend sends the full list once right away and
 * again after every change. Resolves when the subscription is set up; rejects when there
 * is no backend (e.g. the UI opened in a plain browser). It lasts as long as the window.
 */
export async function watchSessions(onChange: (sessions: Session[]) => void): Promise<void> {
  const channel = new Channel<Session[]>(onChange);
  await invoke("watch_sessions", { onChange: channel });
}

/**
 * What `session_open` (and `session_new`) decided; the UI only shows the answer:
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

/**
 * Asks the backend to start a new session in `cwd` with the extra arguments `extra`. It
 * attaches to the new tmux session, or says why it did not start one. Rejects only on an
 * internal failure.
 */
export function newSession(cwd: string, extra: readonly string[]): Promise<Opened> {
  return invoke<Opened>("session_new", { cwd, extra: [...extra] });
}

/**
 * Tells the backend the user has looked at session `id`'s finished turn; the backend then
 * reports it as `idle` instead of `done`. Rejects only on an internal failure.
 */
export function markSeen(id: string): Promise<void> {
  return invoke<void>("session_seen", { id });
}

/**
 * Gives session `id` the title `title` in Pult; an empty title restores the automatic one.
 * The backend then sends the changed list. Rejects with a message when it could not be saved.
 */
export function renameSession(id: string, title: string): Promise<void> {
  return invoke<void>("session_rename", { id, title });
}

/**
 * Archives session `id` (`archived`) or restores it. The backend then sends the changed
 * list. Rejects with a message when it could not be saved.
 */
export function archiveSession(id: string, archived: boolean): Promise<void> {
  return invoke<void>("session_archive", { id, archived });
}

/**
 * Removes session `id`'s background job from Claude Code (its worktree too, when that is
 * safe); the conversation is kept. Resolves to what was done; the backend then sends the
 * changed list. Rejects with a message when it could not be removed.
 */
export function removeSession(id: string): Promise<string> {
  return invoke<string>("session_remove", { id });
}
