// Tests for the preference wrappers against Tauri's IPC mock: prefs_get, prefs_set, the defaults.
import { clearMocks, mockIPC } from "@tauri-apps/api/mocks";
import { afterEach, describe, expect, it } from "vitest";
import { DEFAULT_PREFS, getPrefs, setPrefs, type Prefs } from "./prefs";

afterEach(() => clearMocks());

const saved: Prefs = { optionIsMeta: false, renderer: "dom", notifications: false, historyPerProject: 12 };

describe("DEFAULT_PREFS", () => {
  it("matches the backend's defaults and cannot be changed", () => {
    expect(DEFAULT_PREFS).toEqual({
      optionIsMeta: true,
      renderer: "webgl",
      notifications: true,
      historyPerProject: 5,
    });
    expect(Object.isFrozen(DEFAULT_PREFS)).toBe(true);
  });
});

describe("getPrefs", () => {
  it("invokes prefs_get and passes the answer on", async () => {
    const calls: [string, unknown][] = [];
    mockIPC((cmd, args) => {
      calls.push([cmd, args]);
      return saved;
    });
    await expect(getPrefs()).resolves.toEqual(saved);
    expect(calls).toEqual([["prefs_get", {}]]);
  });
});

describe("setPrefs", () => {
  it("invokes prefs_set with the preferences and returns the saved ones", async () => {
    const calls: [string, unknown][] = [];
    mockIPC((cmd, args) => {
      calls.push([cmd, args]);
      return { ...saved, historyPerProject: 50 };
    });
    await expect(setPrefs({ ...saved, historyPerProject: 99 })).resolves.toEqual({
      ...saved,
      historyPerProject: 50,
    });
    expect(calls).toEqual([["prefs_set", { prefs: { ...saved, historyPerProject: 99 } }]]);
  });

  it("passes a failure message through", async () => {
    mockIPC(() => {
      throw "Cannot save the preferences: disk full";
    });
    await expect(setPrefs(saved)).rejects.toBe("Cannot save the preferences: disk full");
  });
});
