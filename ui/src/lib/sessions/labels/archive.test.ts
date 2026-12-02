// Tests for the archive action: its label, and which sessions can be archived.
import { describe, expect, it } from "vitest";
import { archiveAction } from "./archive";
import { makeSession, stoppedSession } from "../../../testing/session";

describe("archiveAction", () => {
  it("archives a session that is not running", () => {
    expect(archiveAction(stoppedSession())).toEqual({ label: "Archive", blocked: null });
  });

  it("refuses a live session or one whose liveness is unknown", () => {
    expect(archiveAction(makeSession({ status: "working" }))).toEqual({
      label: "Archive",
      blocked: "Stop the session to archive it",
    });
    const unknown = makeSession({ liveness: "unknown", place: null });
    expect(archiveAction(unknown).blocked).toBe(
      "Pult could not tell whether this session is running, so it cannot be archived",
    );
  });

  it("always offers to unarchive an archived session", () => {
    expect(archiveAction(stoppedSession({ archived: true }))).toEqual({
      label: "Unarchive",
      blocked: null,
    });
    expect(archiveAction(makeSession({ archived: true })).blocked).toBeNull();
  });
});
