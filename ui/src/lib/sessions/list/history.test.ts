// Tests for the history limit of a project group.
import { describe, expect, it } from "vitest";
import { HISTORY_LIMIT, limitHistory } from "./history";
import { NOW, makeSession, stoppedSession } from "../../../testing/session";

const ids = (list: { id: string }[]) => list.map((s) => s.id);
const MIN = 60_000;

/** `count` stopped sessions, `old0` the most recent. */
const stopped = (count: number) =>
  Array.from({ length: count }, (_, i) => stoppedSession({ id: `old${i}`, since: NOW - i * MIN }));

describe("limitHistory", () => {
  it("shows five history sessions by default", () => {
    expect(HISTORY_LIMIT).toBe(5);
    expect(limitHistory(stopped(7), null)).toEqual({
      shown: stopped(5),
      hidden: 2,
    });
  });

  it("keeps every current session and the most recent history ones, in order", () => {
    const list = [
      makeSession({ id: "live" }),
      makeSession({ id: "unknown", liveness: "unknown", place: null }),
      // Stopped, but with a background-job record: current, never cut.
      stoppedSession({ id: "job", since: NOW - 20 * MIN, job: { id: "0c3f563e", state: "done", summary: null } }),
      stoppedSession({ id: "older", since: NOW - 5 * MIN }),
      stoppedSession({ id: "newest", since: NOW }),
      stoppedSession({ id: "oldest", since: NOW - 9 * MIN }),
    ];
    const result = limitHistory(list, null, 2);
    expect(ids(result.shown)).toEqual(["live", "unknown", "job", "older", "newest"]);
    expect(result.hidden).toBe(1);
  });

  it("keeps the selected session even past the limit", () => {
    const result = limitHistory(stopped(4), "old3", 2);
    expect(ids(result.shown)).toEqual(["old0", "old1", "old3"]);
    expect(result.hidden).toBe(1);
  });

  it("hides nothing under the limit", () => {
    expect(limitHistory(stopped(3), null).hidden).toBe(0);
    expect(limitHistory([], null)).toEqual({ shown: [], hidden: 0 });
  });
});
