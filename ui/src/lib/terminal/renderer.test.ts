// Tests for the renderer choice: WebGL when it loads, DOM when it fails, disposal on context loss, the DOM renderer when preferred.
import { describe, expect, it, vi } from "vitest";
import { loadRenderer, type WebglLike } from "./renderer";

function webgl() {
  let lost = () => {};
  const addon: WebglLike & { lose(): void } = {
    activate: vi.fn(),
    dispose: vi.fn(),
    onContextLoss: (listener) => {
      lost = listener;
      return { dispose: () => {} };
    },
    lose: () => lost(),
  };
  return addon;
}

describe("loadRenderer", () => {
  it("loads WebGL and disposes it when the context is lost", () => {
    const term = { loadAddon: vi.fn() };
    const addon = webgl();
    expect(loadRenderer(term, () => addon)).toBe("webgl");
    expect(term.loadAddon).toHaveBeenCalledWith(addon);
    addon.lose();
    expect(addon.dispose).toHaveBeenCalledOnce();
  });

  it("keeps the DOM renderer when WebGL cannot start", () => {
    const term = {
      loadAddon: vi.fn(() => {
        throw new Error("WebGL2 not supported");
      }),
    };
    expect(loadRenderer(term, webgl)).toBe("dom");
    expect(loadRenderer({ loadAddon: vi.fn() }, () => {
      throw new Error("no context");
    })).toBe("dom");
  });

  it("keeps the DOM renderer without trying WebGL when that is preferred", () => {
    const term = { loadAddon: vi.fn() };
    const create = vi.fn(webgl);
    expect(loadRenderer(term, create, "dom")).toBe("dom");
    expect(create).not.toHaveBeenCalled();
    expect(term.loadAddon).not.toHaveBeenCalled();
    expect(loadRenderer(term, create, "webgl")).toBe("webgl");
  });
});
