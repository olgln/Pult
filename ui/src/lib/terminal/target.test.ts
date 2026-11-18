// Tests for which terminal the pane shows: the development session for sessions that can be opened here.
import { describe, expect, it } from "vitest";
import { terminalTarget } from "./target";
import { makeSession } from "../../testing/session";

describe("terminalTarget", () => {
  it("shows the development session for sessions in tmux", () => {
    expect(terminalTarget(makeSession({ place: "pult" }))).toBe("dev-session");
    expect(terminalTarget(makeSession({ place: "external" }))).toBe("dev-session");
  });

  it("shows nothing for sessions that run elsewhere", () => {
    expect(terminalTarget(makeSession({ place: "terminal" }))).toBeNull();
    expect(terminalTarget(makeSession({ place: "background" }))).toBeNull();
  });
});
