// Tests for the "started waiting" alerts: what counts as newly waiting, and the notification text.
import { describe, expect, it } from "vitest";
import { alertText, newlyWaiting } from "./alerts";
import { makeSession } from "../../../testing/session";

const waiting = (id: string) => makeSession({ id, status: "needs_you" });
const working = (id: string) => makeSession({ id, status: "working" });

describe("newlyWaiting", () => {
  it("finds nothing in the first list after launch", () => {
    expect(newlyWaiting(null, [waiting("a")])).toEqual([]);
  });

  it("finds sessions that start waiting, and waiting sessions new to the list", () => {
    const a = waiting("a");
    const b = waiting("b");
    expect(newlyWaiting([working("a")], [a, b])).toEqual([a, b]);
  });

  it("skips sessions that already waited, and those that do not wait", () => {
    expect(newlyWaiting([waiting("a")], [waiting("a"), working("b")])).toEqual([]);
  });

  it("does not count a waiting session of unknown liveness", () => {
    const unknown = makeSession({ id: "a", status: "needs_you", liveness: "unknown" });
    expect(newlyWaiting([], [unknown])).toEqual([]);
    const a = waiting("a");
    expect(newlyWaiting([unknown], [a])).toEqual([a]);
  });
});

describe("alertText", () => {
  it("names the session and its project", () => {
    const session = makeSession({ title: "Fix login", project: "acme-api", status: "needs_you" });
    expect(alertText(session)).toEqual({ title: "Fix login", body: "Needs you · acme-api" });
  });

  it("adds what the session is doing, when known", () => {
    const session = makeSession({
      title: "Fix login",
      project: "acme-api",
      doing: { tool: "Bash", detail: "rm -rf build" },
    });
    expect(alertText(session).body).toBe("Needs you · acme-api · Bash: rm -rf build");
  });
});
