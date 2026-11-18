// Session list calls into the Rust side: one `watch_sessions` subscription that streams the full list.
import { Channel, invoke } from "@tauri-apps/api/core";
import type { Session } from "./session";

/**
 * Subscribes to the session list. The backend sends the full list once right away and
 * again after every change. Resolves when the subscription is set up; rejects when there
 * is no backend (e.g. the UI opened in a plain browser). It lasts as long as the window.
 */
export async function watchSessions(onChange: (sessions: Session[]) => void): Promise<void> {
  const channel = new Channel<Session[]>(onChange);
  await invoke("watch_sessions", { onChange: channel });
}
