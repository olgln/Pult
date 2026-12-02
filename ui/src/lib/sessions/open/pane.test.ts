// Tests for the pane note: none over a terminal, the "Open session" offer, opening, the backend's message, a failure.
import { describe, expect, it } from "vitest";
import { NO_PANE, idleText, paneNote } from "./pane";
import { makeSession, stoppedSession } from "../../../testing/session";

const session = makeSession();

describe("idleText", () => {
  it("says a stopped session is not running", () => {
    expect(idleText(stoppedSession())).toBe("Not running.");
  });

  it("says why a session elsewhere or of unknown liveness is not shown", () => {
    expect(idleText(makeSession({ place: "terminal", tmuxSession: null }))).toContain(
      "Open in another terminal.",
    );
    expect(idleText(makeSession({ liveness: "unknown", place: null }))).toContain("could not tell");
  });

  it("falls back to a general line for a live session", () => {
    expect(idleText(makeSession({ tmuxSession: null }))).toBe("Not open in this window.");
  });
});

describe("paneNote", () => {
  it("has no note over a terminal or without a selection", () => {
    expect(paneNote(NO_PANE, session)).toBeNull();
    expect(paneNote({ kind: "terminal", id: "s1", tmuxSession: "pult-a" }, session)).toBeNull();
    expect(paneNote({ kind: "new", tmuxSession: "pult-b" }, session)).toBeNull();
  });

  it("offers to open an idle session, with its folder", () => {
    expect(paneNote({ kind: "idle", id: "s1" }, stoppedSession())).toEqual({
      text: "Not running.",
      detail: "/work/acme-api",
      role: null,
      tone: "quiet",
      action: "Open session",
    });
  });

  it("is a quiet status while opening", () => {
    expect(paneNote({ kind: "opening", id: "s1" }, session)).toMatchObject({
      text: "Opening…",
      role: "status",
      action: null,
    });
  });

  it("shows the backend's message as it is", () => {
    const pane = { kind: "message", id: "s1", text: "Runs in another terminal." } as const;
    expect(paneNote(pane, session)).toMatchObject({
      text: "Runs in another terminal.",
      tone: "warn",
      action: null,
    });
  });

  it("shows a failure with a way to try again", () => {
    expect(paneNote({ kind: "failed", id: "s1", message: "boom" }, session)).toMatchObject({
      text: "Could not open the session: boom",
      role: "alert",
      action: "Try again",
    });
  });
});
