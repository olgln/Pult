// Tests for matching the window shortcuts: ⌘-letters, ⌘, ⌘-digits, other layouts, extra modifiers.
import { describe, expect, it } from "vitest";
import { appShortcut, commandDigit, isCommand } from "./shortcuts";

type Mods = Partial<Record<"meta" | "ctrl" | "alt" | "shift", boolean>>;

const press = (key: string, mods: Mods, code = "") => ({
  key,
  code,
  metaKey: mods.meta ?? false,
  ctrlKey: mods.ctrl ?? false,
  altKey: mods.alt ?? false,
  shiftKey: mods.shift ?? false,
});

const meta = { meta: true };

describe("isCommand", () => {
  it("matches ⌘ + the letter, in either case", () => {
    expect(isCommand(press("k", meta), "k")).toBe(true);
    expect(isCommand(press("K", meta), "k")).toBe(true);
  });

  it("matches the letter's key on a non-Latin layout, not another Latin letter there", () => {
    expect(isCommand(press("л", meta, "KeyK"), "k")).toBe(true);
    expect(isCommand(press("о", meta, "KeyJ"), "k")).toBe(false);
    // Dvorak types "t" on the K key: that is ⌘T, not ⌘K.
    expect(isCommand(press("t", meta, "KeyK"), "k")).toBe(false);
  });

  it("matches ⌘, and the comma key on a non-Latin layout", () => {
    expect(isCommand(press(",", meta, "Comma"), ",")).toBe(true);
    expect(isCommand(press("б", meta, "Comma"), ",")).toBe(true);
    expect(isCommand(press("б", meta, "Period"), ",")).toBe(false);
    expect(isCommand(press("<", { meta: true, shift: true }, "Comma"), ",")).toBe(false);
  });

  it("rejects other letters, a missing ⌘ and extra modifiers", () => {
    expect(isCommand(press("j", meta), "k")).toBe(false);
    expect(isCommand(press("k", {}), "k")).toBe(false);
    expect(isCommand(press("k", { meta: true, ctrl: true }), "k")).toBe(false);
    expect(isCommand(press("k", { meta: true, alt: true }), "k")).toBe(false);
    expect(isCommand(press("k", { meta: true, shift: true }), "k")).toBe(false);
  });
});

describe("commandDigit", () => {
  it("reads ⌘0 … ⌘9, from the key or from the digit key's position", () => {
    for (let d = 0; d <= 9; d++) {
      expect(commandDigit(press(String(d), meta, `Digit${d}`))).toBe(d);
    }
    expect(commandDigit(press("3", meta, "Numpad3"))).toBe(3);
    expect(commandDigit(press("&", meta, "Digit1"))).toBe(1);
  });

  it("is null for other keys, a missing ⌘ and extra modifiers", () => {
    expect(commandDigit(press("k", meta, "KeyK"))).toBeNull();
    expect(commandDigit(press("1", {}, "Digit1"))).toBeNull();
    expect(commandDigit(press("!", { meta: true, shift: true }, "Digit1"))).toBeNull();
    expect(commandDigit(press("1", { meta: true, ctrl: true }, "Digit1"))).toBeNull();
    expect(commandDigit(press("¡", { meta: true, alt: true }, "Digit1"))).toBeNull();
  });
});

describe("appShortcut", () => {
  it("names ⌘N, ⌘K, ⌘, ⌘1 … ⌘9 and ⌘0", () => {
    expect(appShortcut(press("n", meta))).toEqual({ kind: "new" });
    expect(appShortcut(press("k", meta))).toEqual({ kind: "search" });
    expect(appShortcut(press(",", meta))).toEqual({ kind: "settings" });
    expect(appShortcut(press("1", meta))).toEqual({ kind: "row", index: 0 });
    expect(appShortcut(press("9", meta))).toEqual({ kind: "row", index: 8 });
    expect(appShortcut(press("0", meta))).toEqual({ kind: "waiting" });
  });

  it("is null for anything else", () => {
    expect(appShortcut(press("c", meta))).toBeNull();
    expect(appShortcut(press("1", {}))).toBeNull();
    expect(appShortcut(press("n", { meta: true, shift: true }))).toBeNull();
  });
});
