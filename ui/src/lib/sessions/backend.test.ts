// Tests for the session list subscription against Tauri's IPC mock: command, channel, failures.
import { Channel } from "@tauri-apps/api/core";
import { clearMocks, mockIPC } from "@tauri-apps/api/mocks";
import { afterEach, describe, expect, it, vi } from "vitest";
import { watchSessions } from "./backend";
import { makeSession } from "../../testing/session";
import type { Session } from "./session";

afterEach(() => clearMocks());

describe("watchSessions", () => {
  it("invokes watch_sessions with a channel and passes every list on", async () => {
    const calls: string[] = [];
    let channel: Channel<Session[]> | undefined;
    mockIPC((cmd, args) => {
      calls.push(cmd);
      channel = (args as { onChange: Channel<Session[]> }).onChange;
      return null;
    });
    const onChange = vi.fn();
    await watchSessions(onChange);
    expect(calls).toEqual(["watch_sessions"]);
    expect(channel).toBeInstanceOf(Channel);

    const list = [makeSession()];
    channel!.onmessage(list);
    channel!.onmessage([]);
    expect(onChange.mock.calls).toEqual([[list], [[]]]);
  });

  it("passes a command failure through", async () => {
    mockIPC(() => {
      throw "session index failed";
    });
    await expect(watchSessions(vi.fn())).rejects.toBe("session index failed");
  });

  it("rejects instead of throwing when there is no Tauri backend", async () => {
    // No mockIPC: like a plain browser, the Tauri internals are missing.
    await expect(watchSessions(vi.fn())).rejects.toBeInstanceOf(Error);
  });
});
