// The "Remove" action of a background-job session in the header: its label in each step of the confirm, its tooltip, and why the session cannot be removed now.
import { runState, type Session } from "../model/session";

export interface RemoveAction {
  label: "Remove" | "Confirm remove";
  /** The first click asked for a second one. */
  confirming: boolean;
  /** Why the button is disabled, or null when it can be pressed. */
  blocked: string | null;
  /** The tooltip: `blocked`, or what removing does. */
  title: string;
}

/** What removing does, for the tooltip. */
export const REMOVE_HINT =
  "Removes it from Claude Code's background sessions and deletes its worktree if that is safe; the conversation is kept";

const BLOCKED: Record<"live" | "unknown", string> = {
  live: "Stop the session to remove it",
  unknown: "Pult could not tell whether this session is running, so it cannot be removed",
};

/**
 * Null for a session without a background job (no button). Only a job session that is not
 * running can be removed; `confirming` once the first click asked for a second one.
 */
export function removeAction(session: Session, confirming = false): RemoveAction | null {
  if (session.job === null) return null;
  const run = runState(session);
  if (run !== "stopped") {
    return { label: "Remove", confirming: false, blocked: BLOCKED[run], title: BLOCKED[run] };
  }
  const label = confirming ? "Confirm remove" : "Remove";
  return { label, confirming, blocked: null, title: REMOVE_HINT };
}
