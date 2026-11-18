// Tests for the session_open wrapper against Tauri's IPC mock: command, arguments, answers, failures.
import { clearMocks, mockIPC } from "@tauri-apps/api/mocks";
import { afterEach, describe, expect, it } from "vitest";
import { openSession, type Opened } from "./open";

afterEach(() => clearMocks());

describe("openSession", () => {
  it("invokes session_open with the id and passes the answer on", async () => {
    const calls: [string, unknown][] = [];
    const answer: Opened = { result: "attach", tmuxSession: "pult-sample", started: true };
    mockIPC((cmd, args) => {
      calls.push([cmd, args]);
      return answer;
    });
    await expect(openSession("s1")).resolves.toEqual(answer);
    expect(calls).toEqual([["session_open", { id: "s1" }]]);
  });

  it("passes an internal failure through", async () => {
    mockIPC(() => {
      throw "session index failed";
    });
    await expect(openSession("s1")).rejects.toBe("session index failed");
  });
});
