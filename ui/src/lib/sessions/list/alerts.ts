// Which sessions just started waiting for the user, and what their notification says.
import { waitsForYou, type Session } from "../model/session";

/**
 * Sessions that wait for the user in `next` but did not in `previous` (matched by id; a
 * session new to the list counts). With `previous` null, the first list after launch,
 * nothing is new, so opening the app never brings a burst of notifications.
 */
export function newlyWaiting(
  previous: readonly Session[] | null,
  next: readonly Session[],
): Session[] {
  if (previous === null) return [];
  const waited = new Set(previous.filter(waitsForYou).map((s) => s.id));
  return next.filter((s) => waitsForYou(s) && !waited.has(s.id));
}

/** The notification for a waiting session: its title, the project and what it is doing. */
export function alertText(session: Session): { title: string; body: string } {
  const doing = session.doing ? ` · ${session.doing.tool}: ${session.doing.detail}` : "";
  return { title: session.title, body: `Needs you · ${session.project}${doing}` };
}
