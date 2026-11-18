// Tests for the clock: it advances on its period while its owner lives and stops with it.
import { flushSync } from "svelte";
import { afterEach, describe, expect, it, vi } from "vitest";
import { Clock } from "./clock.svelte";

afterEach(() => {
  vi.useRealTimers();
});

describe("Clock", () => {
  it("advances every period and stops when its owner goes", () => {
    vi.useFakeTimers({ toFake: ["setInterval", "clearInterval", "Date"] });
    const start = Date.now();
    let clock: Clock | undefined;
    const stop = $effect.root(() => {
      clock = new Clock(1000);
    });
    flushSync(); // runs the effect that starts the timer
    expect(clock!.now).toBe(start);
    vi.advanceTimersByTime(2500);
    expect(clock!.now).toBe(start + 2000);
    stop();
    expect(vi.getTimerCount()).toBe(0);
  });
});
