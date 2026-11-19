// Tests for the terminal pool view: one terminal per entry, only the shown one visible, ended and reconnect reported by key.
import { fireEvent, render, screen, waitFor } from "@testing-library/svelte";
import { describe, expect, it, vi } from "vitest";
import TerminalPool from "./TerminalPool.svelte";
import { EMPTY_POOL, hidePool, showInPool } from "../../lib/terminal/pool";
import { fakeDeps } from "../../testing/terminal";

vi.mock("../../lib/terminal/defaults", () => ({ defaultDeps: () => { throw new Error("pass deps in tests"); } }));

const twoPooled = showInPool(showInPool(EMPTY_POOL, "pult-a"), "pult-b");

describe("TerminalPool", () => {
  it("mounts every pooled terminal and shows only the shown one", async () => {
    const fake = fakeDeps();
    render(TerminalPool, { pool: twoPooled, onended: vi.fn(), onreconnect: vi.fn(), deps: fake.deps });
    await waitFor(() => expect(fake.open).toHaveBeenCalledTimes(2));
    expect(screen.getAllByRole("region", { name: "Terminal" }).map((r) => r.dataset.tmuxSession)).toEqual(["pult-b"]);
  });

  it("passes the settings to every terminal", async () => {
    const fake = fakeDeps();
    const prefs = { optionIsMeta: false, renderer: "dom" as const };
    render(TerminalPool, { pool: twoPooled, onended: vi.fn(), onreconnect: vi.fn(), prefs, deps: fake.deps });
    await waitFor(() => expect(fake.states).toHaveLength(2));
    expect(fake.terms.map((t) => t.options.macOptionIsMeta)).toEqual([false, false]);
    expect(fake.states).toEqual([
      { kind: "ready", renderer: "dom" },
      { kind: "ready", renderer: "dom" },
    ]);
  });

  it("shows nothing for a hidden pool, keeping the terminals attached", async () => {
    const fake = fakeDeps();
    render(TerminalPool, { pool: hidePool(twoPooled), onended: vi.fn(), onreconnect: vi.fn(), deps: fake.deps });
    await waitFor(() => expect(fake.open).toHaveBeenCalledTimes(2));
    expect(screen.queryByRole("region")).toBeNull();
  });

  it("reports an ended terminal by its key and passes Reconnect to the owner", async () => {
    const fake = fakeDeps();
    const onended = vi.fn();
    const onreconnect = vi.fn();
    render(TerminalPool, { pool: showInPool(EMPTY_POOL, "pult-a"), onended, onreconnect, deps: fake.deps });
    await waitFor(() => expect(screen.getByRole("region").dataset.state).toBe("ready"));
    fake.handlers[0]!.onExit();
    expect(onended).toHaveBeenCalledExactlyOnceWith(1);
    await fireEvent.click(await screen.findByRole("button", { name: "Reconnect" }));
    expect(onreconnect).toHaveBeenCalledOnce();
  });
});
