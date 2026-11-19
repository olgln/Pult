// Tests for the remove action: no button without a job, its label in each step, its tooltip, and which sessions can be removed.
import { describe, expect, it } from "vitest";
import { REMOVE_HINT, removeAction } from "./remove";
import { makeSession, stoppedSession } from "../../../testing/session";

const job = { id: "0c3f563e", state: "done", summary: null } as const;

describe("removeAction", () => {
  it("is null for a session without a background job", () => {
    expect(removeAction(stoppedSession())).toBeNull();
    expect(removeAction(stoppedSession(), true)).toBeNull();
  });

  it("removes a stopped job session, asking for a second click", () => {
    expect(removeAction(stoppedSession({ job }))).toEqual({
      label: "Remove",
      confirming: false,
      blocked: null,
      title: REMOVE_HINT,
    });
    expect(removeAction(stoppedSession({ job }), true)).toEqual({
      label: "Confirm remove",
      confirming: true,
      blocked: null,
      title: REMOVE_HINT,
    });
  });

  it("refuses a live job session or one whose liveness is unknown, even after a first click", () => {
    expect(removeAction(makeSession({ status: "working", job }), true)).toEqual({
      label: "Remove",
      confirming: false,
      blocked: "Stop the session to remove it",
      title: "Stop the session to remove it",
    });
    const unknown = makeSession({ liveness: "unknown", place: null, job });
    expect(removeAction(unknown)!.blocked).toBe(
      "Pult could not tell whether this session is running, so it cannot be removed",
    );
  });
});
