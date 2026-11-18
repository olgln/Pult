// Tests that the placeholder data covers every status and place and stays synthetic.
import { describe, expect, it } from "vitest";
import { NOW } from "../testing/session";
import { sampleSessions } from "./sample";
import { STATUSES } from "./status";

describe("sampleSessions", () => {
  const sessions = sampleSessions(NOW);

  it("covers every status and every place", () => {
    expect(new Set(sessions.map((s) => s.status))).toEqual(new Set(STATUSES));
    expect(new Set(sessions.map((s) => s.place))).toEqual(
      new Set(["pult", "external", "terminal", "background"]),
    );
  });

  it("has unique ids and times in the past", () => {
    expect(new Set(sessions.map((s) => s.id)).size).toBe(sessions.length);
    for (const s of sessions) expect(s.since).toBeLessThanOrEqual(NOW);
  });

  it("gives a doing line only to working sessions and an error only to failed ones", () => {
    for (const s of sessions) {
      expect(s.doing !== null).toBe(s.status === "working");
      expect(s.error !== null).toBe(s.status === "error");
    }
  });

  it("is relative to the given time", () => {
    const later = sampleSessions(NOW + 5000);
    expect(later.map((s) => s.since - 5000)).toEqual(sessions.map((s) => s.since));
  });
});
