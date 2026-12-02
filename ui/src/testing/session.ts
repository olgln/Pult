// Test helpers: a synthetic Session with sensible defaults, and a fake `watch_sessions` subscription.
import { vi } from "vitest";
import type { Session } from "../lib/sessions/model/session";

/** A fixed "now" for tests: 2026-01-01 12:00:00 UTC. */
export const NOW = Date.UTC(2026, 0, 1, 12, 0, 0);

export function makeSession(overrides: Partial<Session> = {}): Session {
  return {
    id: "s1",
    title: "Sample session",
    detail: null,
    project: "acme-api",
    cwd: "/work/acme-api",
    branch: "main",
    status: "idle",
    since: NOW,
    place: "pult",
    doing: null,
    subagents: 0,
    error: null,
    liveness: "alive",
    conflict: false,
    pids: [4242],
    tmuxSession: "pult-acme-api",
    kind: "interactive",
    archived: false,
    job: null,
    ...overrides,
  };
}

/** A session that is not running: no process, no place. */
export function stoppedSession(overrides: Partial<Session> = {}): Session {
  return makeSession({
    status: "not_running",
    place: null,
    liveness: "not_running",
    pids: [],
    tmuxSession: null,
    kind: null,
    ...overrides,
  });
}

/**
 * A fake `watchSessions`: records the subscriber so a test can push lists, and resolves
 * (or rejects with `fail`) like the command would.
 */
export function fakeWatch() {
  let subscriber: ((sessions: Session[]) => void) | null = null;
  const setup = Promise.withResolvers<void>();
  const watch = vi.fn((onChange: (sessions: Session[]) => void) => {
    subscriber = onChange;
    return setup.promise;
  });
  return {
    watch,
    /** Sends a full list, as the backend does on every change. */
    push(sessions: Session[]) {
      subscriber!(sessions);
    },
    ready: () => setup.resolve(),
    fail: (error: unknown) => setup.reject(error),
  };
}
