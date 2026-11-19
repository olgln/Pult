// The "Archive" / "Unarchive" action of the header and of a row: its label, and why a session cannot be archived now.
import { runState, type Session } from "../model/session";

export type Archive = (id: string, archived: boolean) => Promise<void>;

export interface ArchiveAction {
  label: "Archive" | "Unarchive";
  /** Why the button is disabled (its tooltip), or null when it can be pressed. */
  blocked: string | null;
}

const BLOCKED: Record<"live" | "unknown", string> = {
  live: "Stop the session to archive it",
  unknown: "Pult could not tell whether this session is running, so it cannot be archived",
};

/** Only a session that is not running can be archived; an archived one can always come back. */
export function archiveAction(session: Session): ArchiveAction {
  if (session.archived) return { label: "Unarchive", blocked: null };
  const run = runState(session);
  return { label: "Archive", blocked: run === "stopped" ? null : BLOCKED[run] };
}
