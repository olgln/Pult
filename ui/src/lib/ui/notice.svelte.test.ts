// Tests for the header notice: its owner session, its timeout, a newer notice in its place.
import { afterEach, describe, expect, it, vi } from "vitest";
import { HeaderNotice, NOTICE_MS } from "./notice.svelte";

afterEach(() => {
  vi.useRealTimers();
});

const saved = { id: "s1", text: "Saved.", error: false };

describe("HeaderNotice", () => {
  it("shows a notice of the selected session, then clears it after a while", () => {
    vi.useFakeTimers();
    const notice = new HeaderNotice();
    notice.select("s1");
    expect(notice.shown).toBeNull();
    notice.show(saved);
    expect(notice.shown).toEqual(saved);
    vi.advanceTimersByTime(NOTICE_MS - 1);
    expect(notice.shown).not.toBeNull();
    vi.advanceTimersByTime(1);
    expect(notice.shown).toBeNull();
    expect(vi.getTimerCount()).toBe(0);
  });

  it("ignores a notice of a session that is not selected", () => {
    const notice = new HeaderNotice();
    notice.show(saved);
    expect(notice.shown).toBeNull();
    notice.select("s2");
    notice.show(saved);
    expect(notice.shown).toBeNull();
  });

  it("drops the notice when another session is selected, and keeps it for the same one", () => {
    const notice = new HeaderNotice();
    notice.select("s1");
    notice.show(saved);
    notice.select("s1");
    expect(notice.shown).toEqual(saved);
    notice.select(null);
    expect(notice.shown).toBeNull();
    notice.select("s2");
    expect(notice.shown).toBeNull();
  });

  it("restarts the timeout for a newer notice", () => {
    const cancel = vi.fn();
    const schedule = vi.fn(() => cancel);
    const notice = new HeaderNotice(schedule);
    notice.select("s1");
    notice.show(saved);
    notice.show({ ...saved, text: "Failed.", error: true });
    expect(notice.shown?.text).toBe("Failed.");
    expect(schedule).toHaveBeenCalledTimes(2);
    expect(schedule).toHaveBeenCalledWith(expect.any(Function), NOTICE_MS);
    expect(cancel).toHaveBeenCalledOnce();
  });
});
