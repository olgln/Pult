// Tests for removing a background-job session: the confirming click, its timeout, what is ignored, and the notice it leaves.
import { describe, expect, it, vi } from "vitest";
import { HeaderNotice, type Schedule } from "../../ui/notice.svelte";
import { CONFIRM_MS, SessionRemover, type Remove } from "./remover.svelte";
import { makeSession, stoppedSession } from "../../../testing/session";

const job = { id: "0c3f563e", state: "done", summary: null } as const;
const removable = stoppedSession({ job });

/** A remover whose timer runs only when the test says so. */
function setup(answer: () => Promise<string> = () => Promise.resolve("Session removed")) {
  const remove = vi.fn<Remove>(answer);
  const timers: { run: () => void; ms: number; cancelled: boolean }[] = [];
  const schedule: Schedule = (run, ms) => {
    const timer = { run, ms, cancelled: false };
    timers.push(timer);
    return () => (timer.cancelled = true);
  };
  const notice = new HeaderNotice(() => () => {});
  notice.select("s1");
  return { remove, timers, notice, remover: new SessionRemover(notice, remove, schedule) };
}

describe("SessionRemover", () => {
  it("asks for a second click, then removes and shows the backend's message", async () => {
    const { remove, notice, remover, timers } = setup();
    await remover.click(removable);
    expect(remover.armed).toBe("s1");
    expect(timers[0]!.ms).toBe(CONFIRM_MS);
    expect(remove).not.toHaveBeenCalled();
    await remover.click(removable);
    expect(remove).toHaveBeenCalledExactlyOnceWith("s1");
    expect(remover.armed).toBeNull();
    expect(timers[0]!.cancelled).toBe(true);
    expect(notice.shown).toEqual({ id: "s1", text: "Session removed", error: false });
  });

  it("shows a failure as an error", async () => {
    const { notice, remover } = setup(() => Promise.reject("claude rm failed"));
    await remover.click(removable);
    await remover.click(removable);
    expect(notice.shown).toEqual({ id: "s1", text: "claude rm failed", error: true });
  });

  it("goes back to Remove when the time runs out", async () => {
    const { remove, remover, timers } = setup();
    await remover.click(removable);
    timers[0]!.run();
    expect(remover.armed).toBeNull();
    await remover.click(removable);
    expect(remover.armed).toBe("s1");
    expect(remove).not.toHaveBeenCalled();
  });

  it("goes back to Remove on disarm, and a click on another session asks again", async () => {
    const { remove, remover, timers } = setup();
    await remover.click(removable);
    remover.disarm();
    expect(remover.armed).toBeNull();
    expect(timers[0]!.cancelled).toBe(true);
    await remover.click(removable);
    await remover.click(stoppedSession({ id: "s2", job }));
    expect(remover.armed).toBe("s2");
    expect(timers[1]!.cancelled).toBe(true);
    expect(remove).not.toHaveBeenCalled();
  });

  it("ignores no session, a session without a job, and a running one", async () => {
    const { remover } = setup();
    await remover.click(null);
    await remover.click(stoppedSession());
    await remover.click(makeSession({ status: "working", job }));
    expect(remover.armed).toBeNull();
  });

  it("ignores clicks while a removal runs, and takes the next one after", async () => {
    const slow = Promise.withResolvers<string>();
    const { remove, remover } = setup(() => slow.promise);
    await remover.click(removable);
    const pending = remover.click(removable);
    await remover.click(removable);
    expect(remover.armed).toBeNull();
    slow.resolve("Session removed");
    await pending;
    expect(remove).toHaveBeenCalledOnce();
    await remover.click(removable);
    expect(remover.armed).toBe("s1");
  });
});
