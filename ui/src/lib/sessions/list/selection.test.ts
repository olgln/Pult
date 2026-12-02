// Tests for keeping the selection across list updates.
import { describe, expect, it } from "vitest";
import { nextSelection } from "./selection";
import { NOW, makeSession } from "../../../testing/session";

const waitingOld = makeSession({ id: "old", status: "needs_you", since: NOW - 60_000 });
const waitingNew = makeSession({ id: "new", status: "needs_you", since: NOW });
const idle = makeSession({ id: "idle" });

describe("nextSelection", () => {
  it("opens on the longest waiting session with the first list", () => {
    expect(nextSelection(null, [idle, waitingNew, waitingOld], true)).toBe("old");
  });

  it("opens on nothing when nobody waits", () => {
    expect(nextSelection(null, [idle], true)).toBeNull();
  });

  it("keeps the selected session by id", () => {
    expect(nextSelection("idle", [waitingOld, makeSession({ id: "idle", title: "New" })], false)).toBe(
      "idle",
    );
  });

  it("does not select anything later when nothing was selected", () => {
    expect(nextSelection(null, [waitingOld], false)).toBeNull();
  });

  it("falls back to the longest waiting session, or nothing, when the selection is gone", () => {
    expect(nextSelection("gone", [idle, waitingOld], false)).toBe("old");
    expect(nextSelection("gone", [idle], false)).toBeNull();
  });
});
