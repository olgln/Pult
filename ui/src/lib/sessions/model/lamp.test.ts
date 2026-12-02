// Tests for the lamp glyph of each status and the waiting glow.
import { describe, expect, it } from "vitest";
import { GLOW_FULL_MS, glowLevel, lampVariant, sessionLampVariant } from "./lamp";
import { STATUSES } from "./status";
import { makeSession } from "../../../testing/session";

describe("lampVariant", () => {
  it("gives every status its own glyph", () => {
    const variants = STATUSES.map(lampVariant);
    expect(variants).toEqual(["work", "wait", "done", "idle", "error", "off"]);
    expect(new Set(variants).size).toBe(STATUSES.length);
  });
});

describe("sessionLampVariant", () => {
  it("follows the status, or shows the unknown glyph when liveness is unknown", () => {
    expect(sessionLampVariant(makeSession({ status: "working" }))).toBe("work");
    expect(sessionLampVariant(makeSession({ status: "working", liveness: "unknown" }))).toBe(
      "unknown",
    );
  });
});

describe("glowLevel", () => {
  const now = 10 * GLOW_FULL_MS;

  it("grows linearly from 0 to 1 over ten minutes of waiting", () => {
    expect(GLOW_FULL_MS).toBe(10 * 60 * 1000);
    expect(glowLevel("needs_you", now, now)).toBe(0);
    expect(glowLevel("needs_you", now - GLOW_FULL_MS / 4, now)).toBe(0.25);
    expect(glowLevel("needs_you", now - GLOW_FULL_MS, now)).toBe(1);
  });

  it("stays at 1 after ten minutes and at 0 for a start in the future", () => {
    expect(glowLevel("needs_you", now - 3 * GLOW_FULL_MS, now)).toBe(1);
    expect(glowLevel("needs_you", now + 1000, now)).toBe(0);
  });

  it("is 0 for every status that does not wait", () => {
    for (const status of STATUSES.filter((s) => s !== "needs_you")) {
      expect(glowLevel(status, 0, now)).toBe(0);
    }
  });
});
