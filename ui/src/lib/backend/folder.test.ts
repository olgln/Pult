// Tests for the folder picker wrapper against Tauri's IPC mock: one folder, a cancel.
import { clearMocks, mockIPC } from "@tauri-apps/api/mocks";
import { afterEach, describe, expect, it } from "vitest";
import { pickFolder } from "./folder";

afterEach(() => clearMocks());

describe("pickFolder", () => {
  it("asks the dialog plugin for one folder and returns it", async () => {
    const calls: [string, unknown][] = [];
    mockIPC((cmd, args) => {
      calls.push([cmd, args]);
      return "/home/dev/acme-api";
    });
    await expect(pickFolder()).resolves.toBe("/home/dev/acme-api");
    expect(calls).toEqual([
      [
        "plugin:dialog|open",
        { options: { directory: true, multiple: false, title: "Choose a folder" } },
      ],
    ]);
  });

  it("returns null when the picker is cancelled", async () => {
    mockIPC(() => null);
    await expect(pickFolder()).resolves.toBeNull();
  });
});
