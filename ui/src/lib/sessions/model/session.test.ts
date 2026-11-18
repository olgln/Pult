// Tests for what a session's facts mean for the views: run state, waiting, label, branch.
import { describe, expect, it } from "vitest";
import { runState, shownBranch, stateLabel, waitsForYou } from "./session";
import { makeSession, stoppedSession } from "../../../testing/session";

const unknown = makeSession({ liveness: "unknown", place: null, status: "idle" });

describe("runState", () => {
  it("is live, stopped or unknown, with unknown liveness winning over the status", () => {
    expect(runState(makeSession())).toBe("live");
    expect(runState(stoppedSession())).toBe("stopped");
    expect(runState(unknown)).toBe("unknown");
  });
});

describe("waitsForYou", () => {
  it("is true only for a live session that needs the user", () => {
    expect(waitsForYou(makeSession({ status: "needs_you" }))).toBe(true);
    expect(waitsForYou(makeSession({ status: "working" }))).toBe(false);
    expect(waitsForYou({ ...unknown, status: "needs_you" })).toBe(false);
  });
});

describe("stateLabel", () => {
  it("says Unknown when liveness is unknown, the status otherwise", () => {
    expect(stateLabel(makeSession({ status: "done" }))).toBe("Done");
    expect(stateLabel(unknown)).toBe("Unknown");
  });
});

describe("shownBranch", () => {
  it("hides a missing branch and a detached HEAD", () => {
    expect(shownBranch(makeSession({ branch: "perf/search" }))).toBe("perf/search");
    expect(shownBranch(makeSession({ branch: null }))).toBeNull();
    expect(shownBranch(makeSession({ branch: "HEAD" }))).toBeNull();
  });
});
