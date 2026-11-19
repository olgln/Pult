// Tests for the subagent counter in words: none, one, several.
import { describe, expect, it } from "vitest";
import { subagentsText } from "./subagents";

describe("subagentsText", () => {
  it("is null when no subagent works", () => {
    expect(subagentsText(0)).toBeNull();
    expect(subagentsText(-1)).toBeNull();
  });

  it("counts one subagent and several", () => {
    expect(subagentsText(1)).toBe("1 subagent working");
    expect(subagentsText(3)).toBe("3 subagents working");
  });
});
