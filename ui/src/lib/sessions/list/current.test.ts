// Tests for current and history sessions: run state and job records decide; archived history is not counted.
import { describe, expect, it } from "vitest";
import { historyCount, isCurrent } from "./current";
import { makeSession, stoppedSession } from "../../../testing/session";

const job = { id: "0c3f563e", state: "done", summary: null } as const;

describe("isCurrent", () => {
  it("holds for a live session and one whose liveness is unknown", () => {
    expect(isCurrent(makeSession({ status: "working" }))).toBe(true);
    expect(isCurrent(makeSession({ liveness: "unknown", status: "not_running" }))).toBe(true);
  });

  it("holds for a stopped session with a job record, and not for one without", () => {
    expect(isCurrent(stoppedSession({ job }))).toBe(true);
    expect(isCurrent(stoppedSession())).toBe(false);
  });
});

describe("historyCount", () => {
  it("counts the history sessions that are not archived", () => {
    const list = [
      makeSession({ id: "live" }),
      stoppedSession({ id: "job", job }),
      stoppedSession({ id: "old" }),
      stoppedSession({ id: "older" }),
      stoppedSession({ id: "hidden", archived: true }),
    ];
    expect(historyCount(list)).toBe(2);
    expect(historyCount([])).toBe(0);
  });
});
