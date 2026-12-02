// What the views say about where a session runs: its tags (place, conflict, unknown liveness, archived) and why it cannot be opened here.
import { runState, type Place, type Session } from "./session";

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

const ARCHIVED_TAG: Tag = {
  text: "Archived",
  tooltip: "Hidden from the list until it is unarchived",
  warn: false,
};

/** Every tag of a session: where it runs, more than one process, unknown liveness, archived. */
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
  if (session.archived) tags.push(ARCHIVED_TAG);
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
