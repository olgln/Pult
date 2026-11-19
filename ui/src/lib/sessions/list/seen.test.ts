// Tests for when a finished turn counts as seen, and the key of one turn.
import { describe, expect, it } from "vitest";
import { seenKey, sessionToMark } from "./seen";
import { NOW, makeSession } from "../../../testing/session";

const done = makeSession({ id: "d", status: "done" });

describe("sessionToMark", () => {
  it("marks the selected done session while the window has focus", () => {
    expect(sessionToMark(done, true)).toBe("d");
  });

  it("marks nothing without focus, without a selection or for another status", () => {
    expect(sessionToMark(done, false)).toBeNull();
    expect(sessionToMark(null, true)).toBeNull();
    for (const status of ["idle", "working", "needs_you", "error", "not_running"] as const) {
      expect(sessionToMark(makeSession({ status }), true)).toBeNull();
    }
  });
});

describe("seenKey", () => {
  it("joins the id and the start of the status", () => {
    expect(seenKey(makeSession({ id: "d", since: NOW }))).toBe(`d:${NOW}`);
  });
});
