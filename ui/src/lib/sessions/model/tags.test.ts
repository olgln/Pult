// Tests for a session's tags and its place note: where it runs, conflicts, unknown liveness, archived.
import { describe, expect, it } from "vitest";
import { placeNote, sessionTags } from "./tags";
import { makeSession, stoppedSession } from "../../../testing/session";

const unknown = makeSession({ liveness: "unknown", place: null, status: "idle" });
const texts = (overrides: Parameters<typeof makeSession>[0]) =>
  sessionTags(makeSession(overrides)).map((t) => t.text);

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

  it("tags an archived session", () => {
    expect(sessionTags(stoppedSession({ archived: true }))).toEqual([
      { text: "Archived", tooltip: "Hidden from the list until it is unarchived", warn: false },
    ]);
  });

  it("lists several tags in a fixed order", () => {
    expect(
      texts({ place: "external", conflict: true, liveness: "unknown", archived: true }),
    ).toEqual(["External", "2 processes", "Unknown", "Archived"]);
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
