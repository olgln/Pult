// Tests for the settings dialog's state: the draft from the current preferences, saving once at a time.
import { describe, expect, it, vi } from "vitest";
import type { Prefs } from "../backend/prefs";
import { SettingsForm } from "./settings.svelte";

describe("SettingsForm", () => {
  const initial: Prefs = { optionIsMeta: false, renderer: "dom", notifications: true };

  it("starts from the given preferences and sends the edited draft", async () => {
    const save = vi.fn(() => Promise.resolve(true));
    const form = new SettingsForm(initial, save);
    expect(form.value).toEqual(initial);
    form.optionIsMeta = true;
    form.renderer = "webgl";
    form.notifications = false;
    await expect(form.submit()).resolves.toBe(true);
    expect(save).toHaveBeenCalledExactlyOnceWith({
      optionIsMeta: true,
      renderer: "webgl",
      notifications: false,
    });
    expect(form.busy).toBe(false);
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
