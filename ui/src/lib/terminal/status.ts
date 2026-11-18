// The note the terminal pane shows for each connection state, and the action it offers.
import type { TerminalState } from "./mount";

export interface StatusNote {
  text: string;
  /** `alert` for failures, `status` otherwise. */
  role: "status" | "alert";
  /** The label of the button that connects again, if any. */
  action: string | null;
}

/** Null when the terminal is ready (no note over it). */
export function statusNote(state: TerminalState): StatusNote | null {
  switch (state.kind) {
    case "connecting":
      return { text: "Connecting…", role: "status", action: null };
    case "ready":
      return null;
    case "failed":
      return { text: `Could not open the terminal: ${state.message}`, role: "alert", action: "Try again" };
    case "detached":
      return {
        text: "Detached. The session keeps running in tmux.",
        role: "status",
        action: "Reconnect",
      };
  }
}
