// Tests for opening the selected session: once per selection, automatic opens only in tmux, stale answers ignored, the pool.
import { describe, expect, it, vi } from "vitest";
import type { Opened } from "../../backend/sessions";
import { SessionOpener, runsInTmux } from "./opener.svelte";
import { makeSession, stoppedSession } from "../../../testing/session";

/** Lets pending promise callbacks run. */
const settle = () => new Promise((resolve) => setTimeout(resolve, 0));

/** A fake `session_open` whose answers the test gives, call by call. */
function setup() {
  const calls: (PromiseWithResolvers<Opened> & { id: string })[] = [];
  const open = vi.fn((id: string) => {
    const call = { id, ...Promise.withResolvers<Opened>() };
    calls.push(call);
    return call.promise;
  });
  const opener = new SessionOpener(open);
  const attach = async (index: number, tmuxSession: string) => {
    calls[index]!.resolve({ result: "attach", tmuxSession, started: false });
    await settle();
  };
  return { open, calls, opener, attach };
}

const inTmux = (id: string, tmuxSession: string) => makeSession({ id, tmuxSession });

describe("runsInTmux", () => {
  it("is true only for a live session with a tmux session", () => {
    expect(runsInTmux(makeSession())).toBe(true);
    expect(runsInTmux(makeSession({ tmuxSession: null }))).toBe(false);
    expect(runsInTmux(makeSession({ liveness: "unknown" }))).toBe(false);
    expect(runsInTmux(stoppedSession())).toBe(false);
  });
});

describe("SessionOpener", () => {
  it("opens an automatic selection that runs in tmux and shows its terminal", async () => {
    const { open, opener, attach } = setup();
    opener.select(inTmux("a", "pult-a"), false);
    expect(open).toHaveBeenCalledWith("a");
    expect(opener.pane).toEqual({ kind: "opening", id: "a" });
    await attach(0, "pult-a");
    expect(opener.pane).toEqual({ kind: "terminal", id: "a", tmuxSession: "pult-a" });
    expect(opener.pool.shown).toBe("pult-a");
  });

  it("does not open an automatic selection that is not running in tmux", () => {
    const { open, opener } = setup();
    opener.select(stoppedSession({ id: "a" }), false);
    opener.select(stoppedSession({ id: "a" }), false); // a list refresh
    expect(open).not.toHaveBeenCalled();
    expect(opener.pane).toEqual({ kind: "idle", id: "a" });
    opener.select(stoppedSession({ id: "a" }), true); // a click on the row
    expect(open).toHaveBeenCalledOnce();
  });

  it("opens an explicitly selected session, running or not", () => {
    const { open, opener } = setup();
    opener.select(stoppedSession({ id: "a" }), true);
    expect(open).toHaveBeenCalledWith("a");
  });

  it("opens once per selection: not again while opening or attached", async () => {
    const { open, opener, attach } = setup();
    opener.select(inTmux("a", "pult-a"), true);
    opener.select(inTmux("a", "pult-a"), true);
    opener.select(inTmux("a", "pult-a"), false);
    expect(open).toHaveBeenCalledOnce();
    await attach(0, "pult-a");
    opener.select(inTmux("a", "pult-a"), true);
    expect(open).toHaveBeenCalledOnce();
  });

  it("shows the backend's message for a session elsewhere or unknown, and opens it again on a click", async () => {
    const { calls, open, opener } = setup();
    opener.select(makeSession({ id: "a", place: "terminal", tmuxSession: null }), true);
    calls[0]!.resolve({ result: "elsewhere", message: "Runs in another terminal." });
    await settle();
    expect(opener.pane).toEqual({ kind: "message", id: "a", text: "Runs in another terminal." });
    expect(opener.pool.shown).toBeNull();
    opener.select(makeSession({ id: "a", place: null, tmuxSession: null }), true);
    calls[1]!.resolve({ result: "unknown", message: "Pult could not tell." });
    await settle();
    expect(opener.pane).toEqual({ kind: "message", id: "a", text: "Pult could not tell." });
    expect(open).toHaveBeenCalledTimes(2);
  });

  it("shows a failure and tries again", async () => {
    const { calls, opener, attach } = setup();
    opener.select(inTmux("a", "pult-a"), true);
    calls[0]!.reject(new Error("index failed"));
    await settle();
    expect(opener.pane).toEqual({ kind: "failed", id: "a", message: "index failed" });
    opener.open();
    expect(opener.pane).toEqual({ kind: "opening", id: "a" });
    await attach(1, "pult-a");
    expect(opener.pane.kind).toBe("terminal");
  });

  it("ignores an answer for a row that is no longer selected", async () => {
    const { calls, opener, attach } = setup();
    opener.select(inTmux("a", "pult-a"), true);
    opener.select(inTmux("b", "pult-b"), true);
    await attach(0, "pult-a");
    expect(opener.pane).toEqual({ kind: "opening", id: "b" });
    expect(opener.pool.entries).toEqual([]);
    opener.select(stoppedSession({ id: "c" }), false);
    calls[1]!.reject("late failure");
    await settle();
    expect(opener.pane).toEqual({ kind: "idle", id: "c" });
  });

  it("shows nothing when the selection goes, and ignores the pending answer", async () => {
    const { opener, attach } = setup();
    opener.select(inTmux("a", "pult-a"), true);
    opener.select(null, false);
    await attach(0, "pult-a");
    expect(opener.pane).toEqual({ kind: "none" });
    opener.open(); // nothing selected: nothing to open
    expect(opener.pane).toEqual({ kind: "none" });
  });

  it("shows a pooled terminal at once and keeps it hidden but attached meanwhile", async () => {
    const { calls, opener, attach } = setup();
    opener.select(inTmux("a", "pult-a"), true);
    await attach(0, "pult-a");
    // The list did not know the tmux session yet; the last attach did.
    opener.select(stoppedSession({ id: "b" }), true);
    await attach(1, "pult-b");
    expect(opener.pool.entries.map((e) => e.tmuxSession)).toEqual(["pult-b", "pult-a"]);
    opener.select(makeSession({ id: "a", tmuxSession: null }), true);
    expect(opener.pane).toEqual({ kind: "terminal", id: "a", tmuxSession: "pult-a" });
    expect(opener.pool.shown).toBe("pult-a");
    expect(calls).toHaveLength(3); // still asked once for this selection
    await attach(2, "pult-a");
    expect(opener.pool.entries.map((e) => e.key)).toEqual([1, 2]);
  });

  it("drops a hidden terminal that ended, and reopens the shown one that ended on a click", async () => {
    const { open, opener, attach } = setup();
    opener.select(inTmux("a", "pult-a"), true);
    await attach(0, "pult-a");
    opener.select(inTmux("b", "pult-b"), true);
    await attach(1, "pult-b");
    opener.ended(1);
    expect(opener.pool.entries.map((e) => e.tmuxSession)).toEqual(["pult-b"]);
    opener.ended(2);
    expect(opener.pool.entries[0]!.ended).toBe(true);
    opener.select(inTmux("b", "pult-b"), true);
    expect(open).toHaveBeenCalledTimes(3);
    expect(opener.pane).toEqual({ kind: "opening", id: "b" });
    expect(opener.pool.entries).toEqual([]);
  });

  it("shows a new session's terminal with nothing selected, ignoring a pending open", async () => {
    const { open, opener, attach } = setup();
    opener.select(inTmux("a", "pult-a"), true);
    opener.showNew("pult-new");
    expect(opener.pane).toEqual({ kind: "new", tmuxSession: "pult-new" });
    expect(opener.pool.shown).toBe("pult-new");
    await attach(0, "pult-a"); // the older open: ignored
    expect(opener.pane).toEqual({ kind: "new", tmuxSession: "pult-new" });
    opener.select(null, false); // the sidebar selection was cleared: the terminal stays
    expect(opener.pane).toEqual({ kind: "new", tmuxSession: "pult-new" });
    expect(open).toHaveBeenCalledOnce();
  });

  it("finds the new session's row once it runs in its tmux session, then opens it from the pool", async () => {
    const { open, opener, attach } = setup();
    expect(opener.newRow([inTmux("a", "pult-new")])).toBeNull(); // no new session shown
    opener.showNew("pult-new");
    expect(opener.newRow([])).toBeNull();
    expect(opener.newRow([inTmux("a", "pult-a")])).toBeNull();
    const starting = makeSession({ id: "n", tmuxSession: "pult-new", liveness: "unknown" });
    expect(opener.newRow([starting])).toBeNull();
    expect(opener.newRow([inTmux("a", "pult-a"), inTmux("n", "pult-new")])).toBe("n");
    opener.select(inTmux("n", "pult-new"), false);
    expect(opener.pane).toEqual({ kind: "terminal", id: "n", tmuxSession: "pult-new" });
    expect(opener.pool.entries.map((e) => e.key)).toEqual([1]);
    expect(open).toHaveBeenCalledExactlyOnceWith("n");
    await attach(0, "pult-new");
    expect(opener.newRow([inTmux("n", "pult-new")])).toBeNull();
  });

  it("reattaches a new session's terminal that ended on Reconnect", () => {
    const { open, opener } = setup();
    opener.showNew("pult-new");
    opener.ended(1);
    expect(opener.pool.entries[0]!.ended).toBe(true);
    opener.open();
    expect(opener.pane).toEqual({ kind: "new", tmuxSession: "pult-new" });
    expect(opener.pool.entries).toEqual([{ key: 2, tmuxSession: "pult-new", ended: false }]);
    expect(open).not.toHaveBeenCalled();
  });
});
