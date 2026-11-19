// The project folders folded in the sidebar, kept across restarts in the webview's localStorage; read leniently, never fatal.

/** The localStorage key: a JSON array of project names. */
export const COLLAPSED_KEY = "pult.collapsedProjects";

/** The part of `Storage` this module uses; tests pass a stand-in. */
export type StorageLike = Pick<Storage, "getItem" | "setItem">;

/**
 * The folded projects saved last; an empty set when nothing is saved, the value is not a
 * JSON array, or the storage is unavailable. Items that are not strings are skipped.
 */
export function loadCollapsed(storage?: StorageLike): Set<string> {
  try {
    const raw = (storage ?? localStorage).getItem(COLLAPSED_KEY);
    const value: unknown = raw === null ? [] : JSON.parse(raw);
    if (!Array.isArray(value)) return new Set();
    return new Set(value.filter((item): item is string => typeof item === "string"));
  } catch {
    return new Set();
  }
}

/** Saves the folded projects; a storage that is unavailable or full is ignored. */
export function saveCollapsed(collapsed: ReadonlySet<string>, storage?: StorageLike): void {
  try {
    (storage ?? localStorage).setItem(COLLAPSED_KEY, JSON.stringify([...collapsed]));
  } catch {
    // Folding still works for this run; it is just not remembered.
  }
}
