// The session as the backend sends it (`watch_sessions`), and what its facts mean for the views.
import { isLive, statusLabel, type Status } from "../status";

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

export interface Session {
  /** The conversation id. */
  id: string;
  title: string;
  /** Display name of the project folder. */
  project: string;
  /** The project folder, when known. */
  cwd: string | null;
  /** The git branch; `"HEAD"` means a detached head. */
  branch: string | null;
  status: Status;
  /** Last activity (ms since the epoch). */
  since: number;
  place: Place | null;
  /** Only for `working` sessions. */
  doing: Doing | null;
  /** Only for `error` sessions: what went wrong. */
  error: string | null;
  liveness: Liveness;
  /** More than one process runs this conversation. */
  conflict: boolean;
  pids: number[];
  tmuxSession: string | null;
  kind: Kind | null;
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

/** A small tag next to the time or in the header; `warn` tags stand out. */
export interface Tag {
  text: string;
  tooltip: string;
  warn: boolean;
}

const ELSEWHERE_TAG: Tag = {
  text: "Elsewhere",
  tooltip: "Runs outside tmux; Pult shows its status only",
  warn: false,
};

const PLACE_TAGS: Record<Place, Tag | null> = {
  pult: null,
  external: {
    text: "External",
    tooltip: "Runs in a tmux session Pult did not start",
    warn: false,
  },
  terminal: ELSEWHERE_TAG,
  background: ELSEWHERE_TAG,
};

const UNKNOWN_TAG: Tag = {
  text: "Unknown",
  tooltip: "Pult could not tell whether this session is running",
  warn: false,
};

/** Every tag of a session: where it runs, more than one process, unknown liveness. */
export function sessionTags(session: Session): Tag[] {
  const tags: Tag[] = [];
  const place = session.place && PLACE_TAGS[session.place];
  if (place) tags.push(place);
  if (session.conflict) {
    const count = Math.max(2, session.pids.length);
    tags.push({
      text: `${count} processes`,
      tooltip: `${count} claude processes run this conversation. Exit all but one.`,
      warn: true,
    });
  }
  if (runState(session) === "unknown") tags.push(UNKNOWN_TAG);
  return tags;
}

/** Why a session cannot be opened in this window, or null when it can. */
export function placeNote(session: Session): string | null {
  if (session.place === "terminal" || session.place === "background") {
    return session.place === "background" || session.kind === "background"
      ? "Background job. Open it from claude (agents view)."
      : "Open in another terminal. Exit it there to open it here.";
  }
  if (runState(session) === "unknown") {
    return "Pult could not tell whether this session is running, so it does not open or start it.";
  }
  return null;
}
