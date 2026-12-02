// The pool of attached terminals: up to four, keyed by tmux session, most recently shown first; one of them is shown.

/** How many terminals stay attached; showing a fifth closes the least recently shown. */
export const POOL_SIZE = 4;

export interface PoolEntry {
  /** Stable while the entry lives; a new attach to the same session gets a new key. */
  readonly key: number;
  readonly tmuxSession: string;
  /** Its stream ended (detached, session exited) or it never opened. Kept only while shown. */
  readonly ended: boolean;
}

export interface Pool {
  /** Most recently shown first; at most one entry per tmux session. */
  readonly entries: readonly PoolEntry[];
  /** The tmux session on screen, or null when the pane shows no terminal. */
  readonly shown: string | null;
  readonly nextKey: number;
}

export const EMPTY_POOL: Pool = { entries: [], shown: null, nextKey: 1 };

/** Whether `tmuxSession` has an attached terminal that can be shown right away. */
export function hasLive(pool: Pool, tmuxSession: string): boolean {
  return pool.entries.some((e) => e.tmuxSession === tmuxSession && !e.ended);
}

/**
 * Shows `tmuxSession`: its live terminal moves to the front, or a new one is added there
 * (replacing an ended one). Ended terminals of other sessions go, and live ones beyond
 * `size` are closed, least recently shown first.
 */
export function showInPool(pool: Pool, tmuxSession: string, size = POOL_SIZE): Pool {
  const live = pool.entries.find((e) => e.tmuxSession === tmuxSession && !e.ended);
  const front = live ?? { key: pool.nextKey, tmuxSession, ended: false };
  const rest = pool.entries
    .filter((e) => e.tmuxSession !== tmuxSession && !e.ended)
    .slice(0, size - 1);
  return { entries: [front, ...rest], shown: tmuxSession, nextKey: pool.nextKey + (live ? 0 : 1) };
}

/** Shows no terminal; the live ones stay attached, ended ones go. */
export function hidePool(pool: Pool): Pool {
  return { ...pool, entries: pool.entries.filter((e) => !e.ended), shown: null };
}

/**
 * The terminal `key` ended. A hidden one goes at once; the shown one stays (with its
 * "Detached" note) until something else is shown, and no longer counts as attached.
 */
export function endInPool(pool: Pool, key: number): Pool {
  const entry = pool.entries.find((e) => e.key === key);
  if (!entry) return pool;
  const entries =
    entry.tmuxSession === pool.shown
      ? pool.entries.map((e) => (e === entry ? { ...e, ended: true } : e))
      : pool.entries.filter((e) => e !== entry);
  return { ...pool, entries };
}
