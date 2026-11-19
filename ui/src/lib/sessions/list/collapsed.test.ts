// Tests for the folded project folders kept in localStorage: round trip, lenient reading, an unavailable storage.
import { beforeEach, describe, expect, it } from "vitest";
import { COLLAPSED_KEY, loadCollapsed, saveCollapsed, type StorageLike } from "./collapsed";

/** A storage holding one value under the key. */
const holding = (raw: string | null): StorageLike => ({
  getItem: () => raw,
  setItem: () => {},
});

/** A storage that throws on every access, like one the webview refuses. */
const broken: StorageLike = {
  getItem: () => {
    throw new Error("unavailable");
  },
  setItem: () => {
    throw new Error("unavailable");
  },
};

describe("loadCollapsed and saveCollapsed", () => {
  beforeEach(() => localStorage.clear());

  it("round-trips the set through the webview's localStorage by default", () => {
    expect(loadCollapsed()).toEqual(new Set());
    saveCollapsed(new Set(["acme-api", "zeta"]));
    expect(localStorage.getItem(COLLAPSED_KEY)).toBe('["acme-api","zeta"]');
    expect(loadCollapsed()).toEqual(new Set(["acme-api", "zeta"]));
  });

  it("uses the storage it is given", () => {
    const saved = new Map<string, string>();
    const storage: StorageLike = {
      getItem: (key) => saved.get(key) ?? null,
      setItem: (key, value) => void saved.set(key, value),
    };
    saveCollapsed(new Set(["docs-site"]), storage);
    expect(saved.get(COLLAPSED_KEY)).toBe('["docs-site"]');
    expect(loadCollapsed(storage)).toEqual(new Set(["docs-site"]));
    expect(localStorage.getItem(COLLAPSED_KEY)).toBeNull();
  });

  it("reads a missing key, bad JSON or a value that is not an array as nothing folded", () => {
    expect(loadCollapsed(holding(null))).toEqual(new Set());
    expect(loadCollapsed(holding("{not json"))).toEqual(new Set());
    expect(loadCollapsed(holding('{"acme-api":true}'))).toEqual(new Set());
    expect(loadCollapsed(holding('"acme-api"'))).toEqual(new Set());
    expect(loadCollapsed(holding("null"))).toEqual(new Set());
  });

  it("skips items that are not strings", () => {
    expect(loadCollapsed(holding('["acme-api", 3, null, ["zeta"], "zeta"]'))).toEqual(
      new Set(["acme-api", "zeta"]),
    );
  });

  it("treats an unavailable storage as empty and does not throw on save", () => {
    expect(loadCollapsed(broken)).toEqual(new Set());
    expect(() => saveCollapsed(new Set(["acme-api"]), broken)).not.toThrow();
  });
});
