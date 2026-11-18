// Tests for the terminal backend wrapper against Tauri's IPC mock: commands, arguments, channel messages.
import { Channel } from "@tauri-apps/api/core";
import { clearMocks, mockIPC } from "@tauri-apps/api/mocks";
import { afterEach, describe, expect, it, vi } from "vitest";
import { deliver, openLink, openTerminal, type TerminalMessage } from "./terminal";

afterEach(() => clearMocks());

function handlers() {
  return { onData: vi.fn(), onExit: vi.fn() };
}

describe("deliver", () => {
  it("passes bytes on as a Uint8Array and the end message as an exit", () => {
    const h = handlers();
    deliver(new Uint8Array([104, 105]).buffer, h);
    expect(h.onData).toHaveBeenCalledWith(new Uint8Array([104, 105]));
    deliver({ exit: true }, h);
    expect(h.onExit).toHaveBeenCalledOnce();
  });
});

describe("openTerminal", () => {
  it("opens on the tmux session with the size and a channel, then writes, resizes and closes by id", async () => {
    const calls: [string, unknown][] = [];
    let channel: Channel<TerminalMessage> | undefined;
    mockIPC((cmd, args) => {
      calls.push([cmd, args]);
      if (cmd === "terminal_open") {
        channel = (args as { onData: Channel<TerminalMessage> }).onData;
        return 7;
      }
      return null;
    });
    const h = handlers();
    const conn = await openTerminal("pult-sample", 100, 30, h);
    expect(conn.id).toBe(7);
    expect(calls[0]![0]).toBe("terminal_open");
    expect(calls[0]![1]).toMatchObject({ tmuxSession: "pult-sample", cols: 100, rows: 30 });
    expect(channel).toBeInstanceOf(Channel);

    channel!.onmessage(new Uint8Array([65]).buffer);
    expect(h.onData).toHaveBeenCalledWith(new Uint8Array([65]));
    channel!.onmessage({ exit: true });
    expect(h.onExit).toHaveBeenCalledOnce();

    await conn.write("ls\r");
    await conn.resize(120, 40);
    await conn.close();
    expect(calls.slice(1)).toEqual([
      ["terminal_write", { id: 7, data: "ls\r" }],
      ["terminal_resize", { id: 7, cols: 120, rows: 40 }],
      ["terminal_close", { id: 7 }],
    ]);
  });

  it("passes an open failure through", async () => {
    mockIPC(() => {
      throw "could not run tmux: not found";
    });
    await expect(openTerminal("pult-sample", 80, 24, handlers())).rejects.toBe(
      "could not run tmux: not found",
    );
  });
});

describe("openLink", () => {
  it("invokes open_link with the url", async () => {
    const calls: [string, unknown][] = [];
    mockIPC((cmd, args) => {
      calls.push([cmd, args]);
      return null;
    });
    await openLink("https://example.com");
    expect(calls).toEqual([["open_link", { url: "https://example.com" }]]);
  });
});
