// Tests for what a session's facts mean for the views: run state, tags, branch, notes.
import { describe, expect, it } from "vitest";
import {
  placeNote,
  runState,
  sessionTags,
  shownBranch,
  stateLabel,
  waitsForYou,
} from "./session";
import { makeSession, stoppedSession } from "../../testing/session";

const unknown = makeSession({ liveness: "unknown", place: null, status: "idle" });
const texts = (overrides: Parameters<typeof makeSession>[0]) =>
  sessionTags(makeSession(overrides)).map((t) => t.text);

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

describe("sessionTags", () => {
  it("tags sessions that Pult does not own", () => {
    expect(texts({ place: "pult" })).toEqual([]);
    expect(texts({ place: null })).toEqual([]);
    expect(texts({ place: "external" })).toEqual(["External"]);
    expect(texts({ place: "terminal" })).toEqual(["Elsewhere"]);
    expect(texts({ place: "background" })).toEqual(["Elsewhere"]);
  });

  it("gives every tag a tooltip", () => {
    for (const tag of sessionTags(makeSession({ place: "external" }))) {
      expect(tag.tooltip).toBe("Runs in a tmux session Pult did not start");
    }
  });

  it("warns about more than one process", () => {
    const [tag] = sessionTags(makeSession({ conflict: true, pids: [1, 2] }));
    expect(tag).toEqual({
      text: "2 processes",
      tooltip: "2 claude processes run this conversation. Exit all but one.",
      warn: true,
    });
    expect(texts({ conflict: true, pids: [1, 2, 3] })).toEqual(["3 processes"]);
    expect(texts({ conflict: true, pids: [] })).toEqual(["2 processes"]);
  });

  it("tags an unknown liveness", () => {
    expect(sessionTags(unknown)).toEqual([
      {
        text: "Unknown",
        tooltip: "Pult could not tell whether this session is running",
        warn: false,
      },
    ]);
  });

  it("lists several tags in a fixed order", () => {
    expect(texts({ place: "external", conflict: true, liveness: "unknown" })).toEqual([
      "External",
      "2 processes",
      "Unknown",
    ]);
  });
});

describe("placeNote", () => {
  it("lets sessions in tmux and sessions without a process open", () => {
    expect(placeNote(makeSession({ place: "pult" }))).toBeNull();
    expect(placeNote(makeSession({ place: "external" }))).toBeNull();
    expect(placeNote(stoppedSession())).toBeNull();
  });

  it("explains why a session outside tmux cannot be opened", () => {
    expect(placeNote(makeSession({ place: "terminal" }))).toBe(
      "Open in another terminal. Exit it there to open it here.",
    );
    const background = "Background job. Open it from claude (agents view).";
    expect(placeNote(makeSession({ place: "background" }))).toBe(background);
    expect(placeNote(makeSession({ place: "terminal", kind: "background" }))).toBe(background);
  });

  it("neither opens nor starts a session whose liveness is unknown", () => {
    expect(placeNote(unknown)).toContain("could not tell whether this session is running");
  });
});
