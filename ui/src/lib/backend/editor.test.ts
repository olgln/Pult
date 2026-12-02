// Tests for the editor command wrapper against Tauri's IPC mock: open_in_editor.
import { clearMocks, mockIPC } from "@tauri-apps/api/mocks";
import { afterEach, describe, expect, it } from "vitest";
import { openInEditor } from "./editor";

afterEach(() => clearMocks());

describe("openInEditor", () => {
  it("invokes open_in_editor with the id and passes the answer on", async () => {
    const calls: [string, unknown][] = [];
    mockIPC((cmd, args) => {
      calls.push([cmd, args]);
      return { copied: "pult attach 3" };
    });
    await expect(openInEditor("s1")).resolves.toEqual({ copied: "pult attach 3" });
    mockIPC(() => ({ copied: null }));
    await expect(openInEditor("s2")).resolves.toEqual({ copied: null });
    expect(calls).toEqual([["open_in_editor", { id: "s1" }]]);
  });

  it("passes the backend's refusal through", async () => {
    mockIPC(() => {
      throw "The project folder is not known.";
    });
    await expect(openInEditor("s1")).rejects.toBe("The project folder is not known.");
  });
});
