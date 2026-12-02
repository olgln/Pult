// Tests for arrow-key movement in a single-select list: arrows, ends, Home/End, other keys, an empty list.
import { describe, expect, it } from "vitest";
import { moveIndex } from "./listbox";

describe("moveIndex", () => {
  it("moves down and up, stopping at the ends", () => {
    expect(moveIndex(0, 3, "ArrowDown")).toBe(1);
    expect(moveIndex(2, 3, "ArrowDown")).toBe(2);
    expect(moveIndex(2, 3, "ArrowUp")).toBe(1);
    expect(moveIndex(0, 3, "ArrowUp")).toBe(0);
  });

  it("starts at the first or the last option when none is highlighted", () => {
    expect(moveIndex(null, 3, "ArrowDown")).toBe(0);
    expect(moveIndex(null, 3, "ArrowUp")).toBe(2);
  });

  it("jumps to the ends with Home and End", () => {
    expect(moveIndex(1, 3, "Home")).toBe(0);
    expect(moveIndex(null, 3, "End")).toBe(2);
  });

  it("does not move for other keys or an empty list", () => {
    expect(moveIndex(1, 3, "Enter")).toBeNull();
    expect(moveIndex(null, 0, "ArrowDown")).toBeNull();
  });
});
