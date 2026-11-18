// Status lamps: which glyph each status gets, and how strongly a waiting lamp glows.
import type { Status } from "./status";

/** The lamp glyph: arc, glow, check, dot, triangle or hollow circle. */
export type LampVariant = "work" | "wait" | "done" | "idle" | "error" | "off";

const VARIANTS: Record<Status, LampVariant> = {
  working: "work",
  needs_you: "wait",
  done: "done",
  idle: "idle",
  error: "error",
  not_running: "off",
};

export function lampVariant(status: Status): LampVariant {
  return VARIANTS[status];
}

/** Waiting time at which the amber glow reaches its full size. */
export const GLOW_FULL_MS = 10 * 60 * 1000;

/**
 * Glow strength from 0 to 1 for a session that has been waiting since `since`. It grows
 * linearly from 0 to 1 over `GLOW_FULL_MS`; sessions that do not wait never glow.
 */
export function glowLevel(status: Status, since: number, now: number): number {
  if (status !== "needs_you") return 0;
  const waited = Math.max(0, now - since);
  return Math.min(1, waited / GLOW_FULL_MS);
}
