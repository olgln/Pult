// Tests for the real terminal dependencies, with xterm.js and its addons mocked (jsdom has no canvas).
import { afterEach, describe, expect, it, vi } from "vitest";
import { defaultDeps, loadFonts, observeResize } from "./defaults";
import { openLink, openTerminal } from "../backend/terminal";

vi.mock("@xterm/xterm", () => ({ Terminal: vi.fn(function (this: { options: unknown }, o: unknown) { this.options = o; }) }));
vi.mock("@xterm/addon-fit", () => ({ FitAddon: vi.fn(function () {}) }));
vi.mock("@xterm/addon-web-links", () => ({ WebLinksAddon: vi.fn(function (this: { handler: unknown }, h: unknown) { this.handler = h; }) }));
vi.mock("@xterm/addon-webgl", () => ({ WebglAddon: vi.fn(function () {}) }));

afterEach(() => {
  vi.unstubAllGlobals();
});

describe("defaultDeps", () => {
  it("builds xterm.js, its addons and the real backend", async () => {
    const onState = vi.fn();
    const deps = defaultDeps(onState);
    const { Terminal } = await import("@xterm/xterm");
    const { FitAddon } = await import("@xterm/addon-fit");
    const { WebLinksAddon } = await import("@xterm/addon-web-links");
    const { WebglAddon } = await import("@xterm/addon-webgl");

    const term = deps.createTerminal({ fontSize: 13 });
    expect(Terminal).toHaveBeenCalledWith({ fontSize: 13 });
    expect(term).toBeInstanceOf(Terminal);
    expect(deps.createFit()).toBeInstanceOf(FitAddon);
    const activate = vi.fn();
    expect((deps.createLinks(activate) as unknown as { handler: unknown }).handler).toBe(activate);
    expect(WebLinksAddon).toHaveBeenCalledOnce();
    expect(deps.createWebgl()).toBeInstanceOf(WebglAddon);
    expect(deps.open).toBe(openTerminal);
    expect(deps.openLink).toBe(openLink);
    expect(deps.observeResize).toBe(observeResize);
    expect(typeof deps.tokens("--color-screen")).toBe("string");
    await expect(deps.fontsReady()).resolves.toBeUndefined(); // jsdom has no document.fonts
    deps.onState({ kind: "detached" });
    expect(onState).toHaveBeenCalledWith({ kind: "detached" });
  });
});

describe("loadFonts", () => {
  it("loads the regular and bold faces of the mono font", async () => {
    const load = vi.fn(() => Promise.resolve([]));
    const fonts = { load } as unknown as FontFaceSet;
    await loadFonts(fonts, () => ' "JetBrains Mono", monospace');
    expect(load.mock.calls).toEqual([['13px "JetBrains Mono", monospace'], ['bold 13px "JetBrains Mono", monospace']]);
    await loadFonts(fonts, () => "");
    expect(load).toHaveBeenLastCalledWith("bold 13px monospace");
  });

  it("resolves at once without a font API", async () => {
    await expect(loadFonts(undefined, () => "")).resolves.toBeUndefined();
  });
});

describe("observeResize", () => {
  it("observes the element and disconnects on stop", () => {
    const observe = vi.fn();
    const disconnect = vi.fn();
    let callback: () => void = () => {};
    vi.stubGlobal(
      "ResizeObserver",
      vi.fn(function (this: unknown, cb: () => void) {
        callback = cb;
        return { observe, disconnect };
      }),
    );
    const element = document.createElement("div");
    const onResize = vi.fn();
    const stop = observeResize(element, onResize);
    expect(observe).toHaveBeenCalledWith(element);
    callback();
    expect(onResize).toHaveBeenCalledOnce();
    stop();
    expect(disconnect).toHaveBeenCalledOnce();
  });
});
