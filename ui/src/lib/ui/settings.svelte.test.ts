// Tests for the settings dialog's state: the draft from the current preferences, the number's range, saving once at a time.
import { describe, expect, it, vi } from "vitest";
import { DEFAULT_PREFS, type Prefs } from "../backend/prefs";
import { HISTORY_MAX, HISTORY_MIN, SettingsForm, validHistory } from "./settings.svelte";

describe("validHistory", () => {
  it("accepts whole numbers from 1 to 50 only", () => {
    expect([HISTORY_MIN, HISTORY_MAX]).toEqual([1, 50]);
    expect([1, 5, 50].map(validHistory)).toEqual([true, true, true]);
    expect([0, 51, 2.5, Number.NaN, null].map(validHistory)).toEqual([false, false, false, false, false]);
  });
});

describe("SettingsForm", () => {
  const initial: Prefs = { optionIsMeta: false, renderer: "dom", notifications: true, historyPerProject: 7 };

  it("starts from the given preferences and sends the edited draft", async () => {
    const save = vi.fn(() => Promise.resolve(true));
    const form = new SettingsForm(initial, save);
    expect(form.value).toEqual(initial);
    form.optionIsMeta = true;
    form.renderer = "webgl";
    form.notifications = false;
    form.history = 20;
    await expect(form.submit()).resolves.toBe(true);
    expect(save).toHaveBeenCalledExactlyOnceWith({
      optionIsMeta: true,
      renderer: "webgl",
      notifications: false,
      historyPerProject: 20,
    });
    expect(form.busy).toBe(false);
  });

  it("sends nothing while the number is empty or out of range", async () => {
    const save = vi.fn(() => Promise.resolve(true));
    const form = new SettingsForm(DEFAULT_PREFS, save);
    form.history = null;
    expect(form.value).toBeNull();
    await expect(form.submit()).resolves.toBe(false);
    form.history = 51;
    expect(form.value).toBeNull();
    expect(save).not.toHaveBeenCalled();
  });

  it("is busy while saving, ignores a second submit, and reports a failed save", async () => {
    const pending = Promise.withResolvers<boolean>();
    const save = vi.fn(() => pending.promise);
    const form = new SettingsForm(initial, save);
    const first = form.submit();
    expect(form.busy).toBe(true);
    await expect(form.submit()).resolves.toBe(false);
    pending.resolve(false);
    await expect(first).resolves.toBe(false);
    expect(form.busy).toBe(false);
    expect(save).toHaveBeenCalledOnce();
  });
});
