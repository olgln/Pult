// Tests for the ⌘-digit hints: shown after ⌘ is held alone for a moment, hidden on release, chords and blur.
import { flushSync } from "svelte";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { HINT_DELAY_MS, ShortcutHints } from "./hints.svelte";

const key = (type: "keydown" | "keyup", key: string, init: KeyboardEventInit = {}) =>
  window.dispatchEvent(new KeyboardEvent(type, { key, ...init }));
const pressCommand = () => key("keydown", "Meta", { metaKey: true });

let hints: ShortcutHints;
let stop: () => void;

beforeEach(() => {
  vi.useFakeTimers();
  stop = $effect.root(() => {
    hints = new ShortcutHints();
  });
  flushSync(); // the listeners are added
});

afterEach(() => {
  stop();
  vi.useRealTimers();
});

describe("ShortcutHints", () => {
  it("shows after ⌘ is held for the delay, once, and hides when ⌘ is released", () => {
    pressCommand();
    vi.advanceTimersByTime(HINT_DELAY_MS - 1);
    expect(hints.shown).toBe(false);
    vi.advanceTimersByTime(1);
    expect(hints.shown).toBe(true);
    pressCommand(); // a repeat changes nothing
    expect(vi.getTimerCount()).toBe(0);
    key("keydown", "1", { metaKey: true }); // ⌘1 keeps them while ⌘ is down
    expect(hints.shown).toBe(true);
    key("keyup", "Meta");
    expect(hints.shown).toBe(false);
  });

  it("does not show for a quick chord or ⌘ with another modifier", () => {
    pressCommand();
    key("keydown", "c", { metaKey: true });
    vi.advanceTimersByTime(HINT_DELAY_MS);
    expect(hints.shown).toBe(false);
    key("keydown", "Meta", { metaKey: true, shiftKey: true });
    vi.advanceTimersByTime(HINT_DELAY_MS);
    expect(hints.shown).toBe(false);
    key("keydown", "Meta", { metaKey: true, ctrlKey: true });
    key("keydown", "Meta", { metaKey: true, altKey: true });
    vi.advanceTimersByTime(HINT_DELAY_MS);
    expect(hints.shown).toBe(false);
  });

  it("hides on a key without ⌘, a keyup without ⌘ and when the window loses focus", () => {
    const shown = () => {
      pressCommand();
      vi.advanceTimersByTime(HINT_DELAY_MS);
      expect(hints.shown).toBe(true);
    };
    shown();
    key("keydown", "a");
    expect(hints.shown).toBe(false);
    shown();
    key("keyup", "1", { metaKey: true }); // still held
    expect(hints.shown).toBe(true);
    key("keyup", "Shift");
    expect(hints.shown).toBe(false);
    shown();
    window.dispatchEvent(new Event("blur"));
    expect(hints.shown).toBe(false);
  });

  it("stops listening and drops a pending timer when its owner goes", () => {
    pressCommand();
    stop();
    expect(vi.getTimerCount()).toBe(0);
    pressCommand();
    vi.advanceTimersByTime(HINT_DELAY_MS);
    expect(hints.shown).toBe(false);
  });
});
