// Tests for the session command wrappers against Tauri's IPC mock: watch_sessions, session_open, session_new, session_seen, session_rename, session_archive, session_remove.
import { Channel } from "@tauri-apps/api/core";
import { clearMocks, mockIPC } from "@tauri-apps/api/mocks";
import { afterEach, describe, expect, it, vi } from "vitest";
import {
  archiveSession,
  markSeen,
  newSession,
  openSession,
  removeSession,
  renameSession,
  watchSessions,
  type Opened,
} from "./sessions";
import type { Session } from "../sessions/model/session";
import { makeSession } from "../../testing/session";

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

describe("newSession", () => {
  it("invokes session_new with the folder and the extra arguments, even when there are none", async () => {
    const calls: [string, unknown][] = [];
    const answer: Opened = { result: "attach", tmuxSession: "pult-acme-api", started: true };
    mockIPC((cmd, args) => {
      calls.push([cmd, args]);
      return answer;
    });
    await expect(newSession("/home/dev/acme-api", [])).resolves.toEqual(answer);
    await newSession("/home/dev/acme-api", ["--model", "opus"]);
    expect(calls).toEqual([
      ["session_new", { cwd: "/home/dev/acme-api", extra: [] }],
      ["session_new", { cwd: "/home/dev/acme-api", extra: ["--model", "opus"] }],
    ]);
  });

  it("passes the backend's refusal and an internal failure through", async () => {
    mockIPC(() => ({ result: "unknown", message: "The folder does not exist." }));
    await expect(newSession("/home/dev/gone", [])).resolves.toEqual({
      result: "unknown",
      message: "The folder does not exist.",
    });
    mockIPC(() => {
      throw "tmux failed";
    });
    await expect(newSession("/home/dev/acme-api", [])).rejects.toBe("tmux failed");
  });
});

describe("markSeen", () => {
  it("invokes session_seen with the id", async () => {
    const calls: [string, unknown][] = [];
    mockIPC((cmd, args) => {
      calls.push([cmd, args]);
      return null;
    });
    await expect(markSeen("s1")).resolves.toBeNull();
    expect(calls).toEqual([["session_seen", { id: "s1" }]]);
  });

  it("passes an internal failure through", async () => {
    mockIPC(() => {
      throw "state store failed";
    });
    await expect(markSeen("s1")).rejects.toBe("state store failed");
  });
});

describe("renameSession", () => {
  it("invokes session_rename with the id and the title, also an empty one", async () => {
    const calls: [string, unknown][] = [];
    mockIPC((cmd, args) => {
      calls.push([cmd, args]);
      return null;
    });
    await expect(renameSession("s1", "Fix the login")).resolves.toBeNull();
    await renameSession("s1", "");
    expect(calls).toEqual([
      ["session_rename", { id: "s1", title: "Fix the login" }],
      ["session_rename", { id: "s1", title: "" }],
    ]);
  });

  it("passes the backend's message through", async () => {
    mockIPC(() => {
      throw "Cannot rename the session: disk full";
    });
    await expect(renameSession("s1", "x")).rejects.toBe("Cannot rename the session: disk full");
  });
});

describe("archiveSession", () => {
  it("invokes session_archive with the id and the flag", async () => {
    const calls: [string, unknown][] = [];
    mockIPC((cmd, args) => {
      calls.push([cmd, args]);
      return null;
    });
    await expect(archiveSession("s1", true)).resolves.toBeNull();
    await archiveSession("s1", false);
    expect(calls).toEqual([
      ["session_archive", { id: "s1", archived: true }],
      ["session_archive", { id: "s1", archived: false }],
    ]);
  });

  it("passes the backend's message through", async () => {
    mockIPC(() => {
      throw "Cannot archive the session: disk full";
    });
    await expect(archiveSession("s1", true)).rejects.toBe("Cannot archive the session: disk full");
  });
});

describe("removeSession", () => {
  it("invokes session_remove with the id and resolves to the backend's message", async () => {
    const calls: [string, unknown][] = [];
    mockIPC((cmd, args) => {
      calls.push([cmd, args]);
      return "Session removed";
    });
    await expect(removeSession("s1")).resolves.toBe("Session removed");
    expect(calls).toEqual([["session_remove", { id: "s1" }]]);
  });

  it("passes the backend's error through", async () => {
    mockIPC(() => {
      throw "claude rm failed: no such job";
    });
    await expect(removeSession("s1")).rejects.toBe("claude rm failed: no such job");
  });
});
