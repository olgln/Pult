// The session as the UI sees it, and what its place (where it runs) means for the user.
import type { Status } from "./status";

/**
 * Where a session runs:
 * - `pult`: in a tmux session Pult started;
 * - `external`: in a tmux session Pult did not start (can be opened, not managed);
 * - `terminal`: a plain `claude` outside tmux (status only, cannot be opened here);
 * - `background`: a background job (status only, cannot be opened here).
 */
export type Place = "pult" | "external" | "terminal" | "background";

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
  branch: string | null;
  status: Status;
  /** When the current status began (ms since the epoch); for `not_running`, the last activity. */
  since: number;
  place: Place;
  /** Only for `working` sessions. */
  doing: Doing | null;
  /** Only for `error` sessions: what went wrong. */
  error: string | null;
}

/** The small tag shown next to the time, if any. */
export function placeTag(place: Place): string | null {
  switch (place) {
    case "pult":
      return null;
    case "external":
      return "External";
    case "terminal":
    case "background":
      return "Elsewhere";
  }
}

/** Why a session cannot be opened in this window, or null when it can. */
export function placeNote(place: Place): string | null {
  switch (place) {
    case "pult":
    case "external":
      return null;
    case "terminal":
      return "Open in another terminal. Exit it there to open it here.";
    case "background":
      return "Background job. Open it from claude (agents view).";
  }
}
