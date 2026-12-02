// Tests for the terminal pool: most recently shown first, at most four attached, ended terminals kept only while shown.
import { describe, expect, it } from "vitest";
import { EMPTY_POOL, POOL_SIZE, endInPool, hasLive, hidePool, showInPool, type Pool } from "./pool";

const names = (pool: Pool) => pool.entries.map((e) => e.tmuxSession);
const showAll = (...sessions: string[]) => sessions.reduce((pool, s) => showInPool(pool, s), EMPTY_POOL);

describe("showInPool", () => {
  it("adds a new terminal in front and shows it", () => {
    const pool = showAll("pult-a", "pult-b");
    expect(names(pool)).toEqual(["pult-b", "pult-a"]);
    expect(pool.shown).toBe("pult-b");
    expect(pool.entries.map((e) => e.key)).toEqual([2, 1]);
  });

  it("moves a pooled terminal to the front and keeps its key", () => {
    const pool = showInPool(showAll("pult-a", "pult-b"), "pult-a");
    expect(names(pool)).toEqual(["pult-a", "pult-b"]);
    expect(pool.entries[0]!.key).toBe(1);
    expect(pool.nextKey).toBe(3);
  });

  it("closes the least recently shown when a fifth is needed", () => {
    expect(POOL_SIZE).toBe(4);
    const pool = showAll("pult-a", "pult-b", "pult-c", "pult-d", "pult-b", "pult-e");
    expect(names(pool)).toEqual(["pult-e", "pult-b", "pult-d", "pult-c"]);
  });

  it("honours a smaller size", () => {
    expect(names(showInPool(showAll("pult-a", "pult-b"), "pult-c", 2))).toEqual([
      "pult-c",
      "pult-b",
    ]);
  });

  it("replaces an ended terminal of the same session with a new one", () => {
    const before = showAll("pult-a");
    const ended = endInPool(before, 1);
    const pool = showInPool(ended, "pult-a");
    expect(pool.entries).toEqual([{ key: 2, tmuxSession: "pult-a", ended: false }]);
  });

  it("drops an ended terminal once another session is shown", () => {
    const ended = endInPool(showAll("pult-a"), 1);
    expect(names(showInPool(ended, "pult-b"))).toEqual(["pult-b"]);
  });
});

describe("hidePool", () => {
  it("shows nothing, keeps live terminals and drops ended ones", () => {
    const pool = endInPool(showAll("pult-a", "pult-b"), 2);
    const hidden = hidePool(pool);
    expect(hidden.shown).toBeNull();
    expect(names(hidden)).toEqual(["pult-a"]);
  });
});

describe("endInPool", () => {
  it("drops a hidden terminal at once", () => {
    const pool = endInPool(showAll("pult-a", "pult-b"), 1);
    expect(names(pool)).toEqual(["pult-b"]);
  });

  it("keeps the shown terminal, marked ended and no longer live", () => {
    const pool = endInPool(showAll("pult-a", "pult-b"), 2);
    expect(pool.entries[0]).toEqual({ key: 2, tmuxSession: "pult-b", ended: true });
    expect(pool.shown).toBe("pult-b");
    expect(hasLive(pool, "pult-b")).toBe(false);
    expect(hasLive(pool, "pult-a")).toBe(true);
  });

  it("ignores an unknown key", () => {
    const pool = showAll("pult-a");
    expect(endInPool(pool, 9)).toBe(pool);
  });
});
