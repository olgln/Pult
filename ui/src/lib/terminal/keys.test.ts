// Tests for macOS key handling in the terminal: xterm.js keys, app keys, our own sequences.
import { describe, expect, it, vi } from "vitest";
import { COMMAND_KEYS, SHIFT_ENTER, keyAction, keyHandler, type KeyEventLike } from "./keys";

type Mods = Partial<Pick<KeyEventLike, "metaKey" | "ctrlKey" | "altKey" | "shiftKey" | "isComposing">>;

function key(k: string, mods: Mods = {}, type = "keydown"): KeyEventLike {
  return {
    type,
    key: k,
    metaKey: false,
    ctrlKey: false,
    altKey: false,
    shiftKey: false,
    isComposing: false,
    ...mods,
  };
}

describe("keyAction", () => {
  it("leaves ordinary, Ctrl, Option and Esc keys to xterm.js", () => {
    for (const event of [
      key("a"),
      key("п"),
      key("Enter"),
      key("Escape"),
      key("c", { ctrlKey: true }),
      key("b", { ctrlKey: true }),
      key("Enter", { altKey: true }),
      key("ArrowLeft", { altKey: true }),
      key("p", { altKey: true }),
      key("Tab", { shiftKey: true }),
      key("Enter", { shiftKey: true, ctrlKey: true }),
    ]) {
      expect(keyAction(event), JSON.stringify(event)).toEqual({ kind: "xterm" });
    }
  });

  it("sends ESC CR for Shift+Enter", () => {
    expect(keyAction(key("Enter", { shiftKey: true }))).toEqual({ kind: "send", data: SHIFT_ENTER });
    expect(SHIFT_ENTER).toBe("\x1b\r");
  });

  it("gives ⌘ shortcuts to the app, except ⌘A", () => {
    for (const k of ["k", "n", "c", "v", "q", "w", "1"]) {
      expect(keyAction(key(k, { metaKey: true })), k).toEqual({ kind: "app" });
    }
    expect(keyAction(key("a", { metaKey: true }))).toEqual({ kind: "xterm" });
    expect(keyAction(key("a", { metaKey: true, shiftKey: true }))).toEqual({ kind: "app" });
  });

  it("never types the window's ⌘-digits, even with extra modifiers", () => {
    for (const d of "0123456789") {
      expect(keyAction(key(d, { metaKey: true })), d).toEqual({ kind: "app" });
    }
    expect(keyAction(key("!", { metaKey: true, shiftKey: true }))).toEqual({ kind: "app" });
    expect(keyAction(key("Meta", { metaKey: true }))).toEqual({ kind: "app" });
  });

  it("maps ⌘ + arrows and Backspace to line editing keys", () => {
    for (const [k, data] of Object.entries(COMMAND_KEYS)) {
      expect(keyAction(key(k, { metaKey: true }))).toEqual({ kind: "send", data });
    }
    expect(keyAction(key("ArrowLeft", { metaKey: true, shiftKey: true }))).toEqual({ kind: "app" });
  });

  it("never interferes with an input method", () => {
    expect(keyAction(key("Enter", { shiftKey: true, isComposing: true }))).toEqual({ kind: "xterm" });
    expect(keyAction(key("k", { metaKey: true, isComposing: true }))).toEqual({ kind: "xterm" });
  });
});

describe("keyHandler", () => {
  function event(k: string, mods: Mods = {}, type = "keydown") {
    const e = new KeyboardEvent(type, { key: k, cancelable: true, ...mods });
    return e;
  }

  it("writes a send key once, on keydown, and swallows the rest", () => {
    const term = { input: vi.fn() };
    const handle = keyHandler(term);
    const down = event("Enter", { shiftKey: true });
    expect(handle(down)).toBe(false);
    expect(down.defaultPrevented).toBe(true);
    expect(handle(event("Enter", { shiftKey: true }, "keypress"))).toBe(false);
    expect(handle(event("Enter", { shiftKey: true }, "keyup"))).toBe(false);
    expect(term.input).toHaveBeenCalledOnce();
    expect(term.input).toHaveBeenCalledWith("\x1b\r", true);
  });

  it("lets xterm.js keys through and hands app keys on untouched", () => {
    const term = { input: vi.fn() };
    const handle = keyHandler(term);
    expect(handle(event("x"))).toBe(true);
    const appKey = event("k", { metaKey: true });
    expect(handle(appKey)).toBe(false);
    expect(appKey.defaultPrevented).toBe(false);
    expect(term.input).not.toHaveBeenCalled();
  });
});
