// Tests for the live session list: states, updates, selection, failures.
import { describe, expect, it } from "vitest";
import { SessionList } from "./list.svelte";
import { NOW, fakeWatch, makeSession } from "../../../testing/session";

const waiting = makeSession({ id: "w", status: "needs_you", since: NOW - 60_000 });
const idle = makeSession({ id: "i" });

function started() {
  const fake = fakeWatch();
  const list = new SessionList(fake.watch);
  list.start();
  return { fake, list };
}

describe("SessionList", () => {
  it("loads, then holds every list the backend sends", () => {
    const { fake, list } = started();
    expect(fake.watch).toHaveBeenCalledOnce();
    expect(list.state).toBe("loading");
    expect(list.sessions).toEqual([]);
    fake.push([idle]);
    expect(list.state).toBe("ready");
    expect(list.sessions).toEqual([idle]);
    fake.push([]);
    expect(list.sessions).toEqual([]);
    expect(list.error).toBeNull();
  });

  it("selects the longest waiting session with the first list and keeps a chosen one", () => {
    const { fake, list } = started();
    fake.push([idle, waiting]);
    expect(list.selected).toBe(waiting);
    list.select("i");
    const renamed = makeSession({ id: "i", title: "Renamed" });
    fake.push([renamed, waiting]);
    expect(list.selectedId).toBe("i");
    expect(list.selected).toBe(renamed);
  });

  it("falls back when the selected session disappears", () => {
    const { fake, list } = started();
    fake.push([idle]);
    expect(list.selected).toBeNull();
    list.select("i");
    fake.push([waiting]);
    expect(list.selectedId).toBe("w");
  });

  it("selects nothing after deselect, and later lists keep it so", () => {
    const { fake, list } = started();
    fake.push([idle, waiting]);
    list.deselect();
    expect(list.selected).toBeNull();
    fake.push([idle, waiting]);
    expect(list.selectedId).toBeNull();
  });

  it("stays ready when the subscription is set up", async () => {
    const { fake, list } = started();
    fake.push([idle]);
    fake.ready();
    await Promise.resolve();
    expect(list.state).toBe("ready");
  });

  it("is unavailable with the reason when the subscription fails", async () => {
    const { fake, list } = started();
    fake.fail(new Error("no backend"));
    await expect.poll(() => list.state).toBe("unavailable");
    expect(list.error).toBe("no backend");
  });

  it("takes a non-Error reason as text", async () => {
    const { fake, list } = started();
    fake.fail("index failed");
    await expect.poll(() => list.error).toBe("index failed");
  });

  it("uses the real backend by default", async () => {
    // jsdom has no Tauri internals, like a plain browser.
    const list = new SessionList();
    list.start();
    await expect.poll(() => list.state).toBe("unavailable");
  });
});
