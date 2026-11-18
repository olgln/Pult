// Tests for matching ⌘-letter shortcuts.
import { describe, expect, it } from "vitest";
import { isCommand } from "./shortcuts";

const press = (key: string, mods: Partial<Record<"meta" | "ctrl" | "alt" | "shift", boolean>>) => ({
  key,
  metaKey: mods.meta ?? false,
  ctrlKey: mods.ctrl ?? false,
  altKey: mods.alt ?? false,
  shiftKey: mods.shift ?? false,
});

describe("isCommand", () => {
  it("matches ⌘ + the letter, in either case", () => {
    expect(isCommand(press("k", { meta: true }), "k")).toBe(true);
    expect(isCommand(press("K", { meta: true }), "k")).toBe(true);
  });

  it("rejects other letters, a missing ⌘ and extra modifiers", () => {
    expect(isCommand(press("j", { meta: true }), "k")).toBe(false);
    expect(isCommand(press("k", {}), "k")).toBe(false);
    expect(isCommand(press("k", { meta: true, ctrl: true }), "k")).toBe(false);
    expect(isCommand(press("k", { meta: true, alt: true }), "k")).toBe(false);
    expect(isCommand(press("k", { meta: true, shift: true }), "k")).toBe(false);
  });
});
