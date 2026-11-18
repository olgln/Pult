// The folders the "New session" dialog offers: recent ones from the list, a picked one, and how a path is shown.
import type { Session } from "../model/session";

/** A folder offered in the "New session" dialog. */
export interface Folder {
  cwd: string;
  /** Display name of the project folder. */
  project: string;
}

/** The distinct folders of `sessions`, most recently active first, at most `limit`. */
export function recentFolders(sessions: readonly Session[], limit = 8): Folder[] {
  const folders: Folder[] = [];
  const seen = new Set<string>();
  for (const session of [...sessions].sort((a, b) => b.since - a.since)) {
    if (session.cwd === null || seen.has(session.cwd)) continue;
    seen.add(session.cwd);
    folders.push({ cwd: session.cwd, project: session.project });
  }
  return folders.slice(0, limit);
}

/** The last part of a folder path as its display name, e.g. `acme-api`. */
export function folderName(path: string): string {
  return path.split("/").filter((part) => part !== "").at(-1) ?? path;
}

/** `folders` with `cwd` first when it is not among them (a folder chosen in the picker). */
export function withFolder(folders: readonly Folder[], cwd: string | null): Folder[] {
  if (cwd === null || folders.some((f) => f.cwd === cwd)) return [...folders];
  return [{ cwd, project: folderName(cwd) }, ...folders];
}

/** A home folder at the start of a path: `Users/<name>` (macOS) or `home/<name>`. */
const HOME = /^\/(?:Users|home)\/[^/]+(?=\/|$)/;

/** The path with a home folder prefix shown as `~`, e.g. `~/work/acme-api`. */
export function shortPath(path: string): string {
  return path.replace(HOME, "~");
}
