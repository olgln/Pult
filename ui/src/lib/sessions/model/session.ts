// The session as the backend sends it (`watch_sessions`), and its run state, label and branch for the views.
import { isLive, statusLabel, type Status } from "./status";

/**
 * Where a live session runs:
 * - `pult`: in a tmux session Pult started;
 * - `external`: in a tmux session Pult did not start (can be opened, not managed);
 * - `terminal`: a plain `claude` outside tmux (status only, cannot be opened here);
 * - `background`: a background job (status only, cannot be opened here).
 * `null` when no process is known (not running, or liveness unknown).
 */
export type Place = "pult" | "external" | "terminal" | "background";

/** Whether a process runs the session; `unknown` when Pult could not tell. */
export type Liveness = "alive" | "unknown" | "not_running";

/** What kind of process runs the session, when one is known. */
export type Kind = "interactive" | "background" | "other";

/** What a working session is doing right now, e.g. `Bash` + `npm run build`. */
export interface Doing {
  tool: string;
  detail: string;
}

/** The state of Claude Code's background-job record; `blocked` waits for the user's input. */
export type JobState = "working" | "done" | "blocked" | "other";

/** Claude Code's background-job record of a conversation. */
export interface Job {
  /** Claude Code's id of the job, e.g. `0c3f563e`. */
  id: string;
  state: JobState;
  /** What the job is about or has done, in a line; null when the record has none. */
  summary: string | null;
}

export interface Session {
  /** The conversation id. */
  id: string;
  title: string;
  /**
   * A generated title or the first prompt, when it differs from `title`; tells
   * same-titled sessions apart.
   */
  detail: string | null;
  /** Display name of the project folder. */
  project: string;
  /** The project folder, when known. */
  cwd: string | null;
  /** The git branch; `"HEAD"` means a detached head. */
  branch: string | null;
  status: Status;
  /**
   * When the current status began, for a live session; the last activity otherwise
   * (ms since the epoch).
   */
  since: number;
  place: Place | null;
  /** Only for `working` sessions. */
  doing: Doing | null;
  /** How many subagents of this session are working right now; 0 normally. */
  subagents: number;
  /** Only for `error` sessions: what went wrong. */
  error: string | null;
  liveness: Liveness;
  /** More than one process runs this conversation. */
  conflict: boolean;
  pids: number[];
  tmuxSession: string | null;
  kind: Kind | null;
  /** The user archived it in Pult: hidden from the list unless archived sessions are shown. */
  archived: boolean;
  /** Claude Code's background-job record for this conversation, when it has one. */
  job: Job | null;
}

/**
 * How the list treats a session: `live` (has a process), `unknown` (Pult could not tell;
 * shown neither as running nor as startable) or `stopped` (history). Running comes from
 * `status`; `liveness: "unknown"` overrides it.
 */
export type RunState = "live" | "unknown" | "stopped";

export function runState(session: Session): RunState {
  if (session.liveness === "unknown") return "unknown";
  return isLive(session.status) ? "live" : "stopped";
}

/** Whether the session belongs in the "Needs you" block. */
export function waitsForYou(session: Session): boolean {
  return session.status === "needs_you" && runState(session) === "live";
}

/** The state in words for the header. */
export function stateLabel(session: Session): string {
  return runState(session) === "unknown" ? "Unknown" : statusLabel(session.status);
}

/** The branch worth showing: none for a missing branch or a detached `HEAD`. */
export function shownBranch(session: Session): string | null {
  return session.branch === "HEAD" ? null : session.branch;
}
