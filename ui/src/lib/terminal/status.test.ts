// Tests for the terminal pane's notes per connection state.
import { describe, expect, it } from "vitest";
import { statusNote } from "./status";

describe("statusNote", () => {
  it("has a note for every state but ready", () => {
    expect(statusNote({ kind: "connecting" })).toEqual({ text: "Connecting…", role: "status", action: null });
    expect(statusNote({ kind: "ready", renderer: "webgl" })).toBeNull();
    expect(statusNote({ kind: "failed", message: "no tmux" })).toEqual({
      text: "Could not open the terminal: no tmux",
      role: "alert",
      action: "Try again",
    });
    expect(statusNote({ kind: "detached" })?.action).toBe("Reconnect");
  });
});
