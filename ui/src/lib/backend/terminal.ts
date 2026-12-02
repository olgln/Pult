// Terminal calls into the Rust side: open a PTY on a tmux session, write, resize, close; open links.
import { Channel, invoke } from "@tauri-apps/api/core";

/** What the terminal's output channel carries: raw bytes, then one end-of-stream message. */
export type TerminalMessage = ArrayBuffer | { exit: true };

export interface TerminalHandlers {
  /** Output bytes; not necessarily whole UTF-8 characters (xterm.js joins them). */
  onData(bytes: Uint8Array): void;
  /** The output ended: the tmux client detached or the session ended. */
  onExit(): void;
}

/** An open terminal on the Rust side. */
export interface TerminalConnection {
  readonly id: number;
  write(data: string): Promise<void>;
  resize(cols: number, rows: number): Promise<void>;
  /** Detaches the tmux client; the session keeps running. */
  close(): Promise<void>;
}

/** Routes one channel message to the handlers. */
export function deliver(message: TerminalMessage, handlers: TerminalHandlers): void {
  if (message instanceof ArrayBuffer) {
    handlers.onData(new Uint8Array(message));
  } else {
    handlers.onExit();
  }
}

/** Opens a terminal of `cols` × `rows` attached to the tmux session `tmuxSession`. */
export async function openTerminal(
  tmuxSession: string,
  cols: number,
  rows: number,
  handlers: TerminalHandlers,
): Promise<TerminalConnection> {
  const onData = new Channel<TerminalMessage>((message) => deliver(message, handlers));
  const id = await invoke<number>("terminal_open", { tmuxSession, cols, rows, onData });
  return {
    id,
    write: (data) => invoke("terminal_write", { id, data }),
    resize: (cols, rows) => invoke("terminal_resize", { id, cols, rows }),
    close: () => invoke("terminal_close", { id }),
  };
}

/** Opens an http(s) link in the default browser; the Rust side checks the URL again. */
export function openLink(url: string): Promise<void> {
  return invoke("open_link", { url });
}
