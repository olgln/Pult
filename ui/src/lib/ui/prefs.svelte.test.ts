// Tests for the preferences state: defaults until loaded, a failed load, saving the backend's answer, a failed save and its error.
import { describe, expect, it, vi } from "vitest";
import { DEFAULT_PREFS, type Prefs } from "../backend/prefs";
import { Preferences, type PrefsApi } from "./prefs.svelte";

vi.mock("../backend/prefs", async (original) => ({
  ...(await original<typeof import("../backend/prefs")>()),
  getPrefs: vi.fn(() => Promise.resolve({ ...saved })),
  setPrefs: vi.fn(),
}));

const saved: Prefs = { optionIsMeta: false, renderer: "dom", notifications: false, historyPerProject: 9 };

function fakeApi() {
  return {
    get: vi.fn<PrefsApi["get"]>(() => Promise.resolve({ ...saved })),
    set: vi.fn<PrefsApi["set"]>((prefs) => Promise.resolve({ ...prefs, historyPerProject: 50 })),
  };
}

describe("Preferences", () => {
  it("has the defaults until loaded, then the saved ones", async () => {
    const api = fakeApi();
    const prefs = new Preferences(api);
    expect(prefs.current).toEqual(DEFAULT_PREFS);
    await prefs.load();
    expect(prefs.current).toEqual(saved);
    expect(api.get).toHaveBeenCalledOnce();
  });

  it("keeps the defaults when loading fails", async () => {
    const api = fakeApi();
    api.get.mockRejectedValueOnce(new Error("no backend"));
    const prefs = new Preferences(api);
    await prefs.load();
    expect(prefs.current).toEqual(DEFAULT_PREFS);
    expect(prefs.error).toBeNull();
  });

  it("saves and adopts the backend's normalised answer", async () => {
    const api = fakeApi();
    const prefs = new Preferences(api);
    const next = { ...saved, historyPerProject: 80 };
    await expect(prefs.save(next)).resolves.toBe(true);
    expect(api.set).toHaveBeenCalledExactlyOnceWith(next);
    expect(prefs.current).toEqual({ ...saved, historyPerProject: 50 });
  });

  it("keeps the current ones and the error text when saving fails, until dismissed or saved", async () => {
    const api = fakeApi();
    api.set.mockRejectedValueOnce("Cannot save the settings: disk full");
    const prefs = new Preferences(api);
    await expect(prefs.save(saved)).resolves.toBe(false);
    expect(prefs.current).toEqual(DEFAULT_PREFS);
    expect(prefs.error).toBe("Cannot save the settings: disk full");
    prefs.dismissError();
    expect(prefs.error).toBeNull();
    api.set.mockRejectedValueOnce(new Error("broken"));
    await prefs.save(saved);
    expect(prefs.error).toBe("broken");
    await prefs.save(saved);
    expect(prefs.error).toBeNull();
  });

  it("uses the backend calls by default", async () => {
    const prefs = new Preferences();
    await prefs.load();
    expect(prefs.current).toEqual(saved);
  });
});
