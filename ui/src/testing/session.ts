// Test helper: builds a synthetic Session with sensible defaults.
import type { Session } from "../lib/session";

/** A fixed "now" for tests: 2026-01-01 12:00:00 UTC. */
export const NOW = Date.UTC(2026, 0, 1, 12, 0, 0);

export function makeSession(overrides: Partial<Session> = {}): Session {
  return {
    id: "s1",
    title: "Sample session",
    project: "acme-api",
    branch: "main",
    status: "idle",
    since: NOW,
    place: "pult",
    doing: null,
    error: null,
    ...overrides,
  };
}
