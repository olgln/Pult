// What the terminal needs from outside: the parts of xterm.js it uses, the backend, the DOM; tests pass fakes.
import type { ITerminalAddon, ITerminalOptions, Terminal } from "@xterm/xterm";
import type { Prefs } from "../backend/prefs";
import type { TerminalConnection, TerminalHandlers } from "../backend/terminal";
import type { TokenReader } from "./options";
import type { Renderer, WebglLike } from "./renderer";

/** The part of xterm.js's Terminal used here. */
export type XTerm = Pick<
  Terminal,
  | "cols"
  | "rows"
  | "open"
  | "loadAddon"
  | "write"
  | "onData"
  | "onResize"
  | "focus"
  | "dispose"
  | "attachCustomKeyEventHandler"
  | "input"
  | "options"
>;

/** The settings a terminal follows: "Option key is Meta" (live) and the renderer (when it opens). */
export type TerminalPrefs = Pick<Prefs, "optionIsMeta" | "renderer">;

export interface FitLike extends ITerminalAddon {
  fit(): void;
}

export type TerminalState =
  | { kind: "connecting" }
  | { kind: "ready"; renderer: Renderer }
  | { kind: "failed"; message: string }
  | { kind: "detached" };

/** Everything the terminal needs from outside; tests pass fakes. */
export interface TerminalDeps {
  createTerminal(options: ITerminalOptions): XTerm;
  createFit(): FitLike;
  createLinks(activate: (event: MouseEvent, uri: string) => void): ITerminalAddon;
  createWebgl(): WebglLike;
  open(
    tmuxSession: string,
    cols: number,
    rows: number,
    handlers: TerminalHandlers,
  ): Promise<TerminalConnection>;
  openLink(url: string): Promise<void>;
  /** Calls `onResize` when `element` changes size; returns the function that stops it. */
  observeResize(element: HTMLElement, onResize: () => void): () => void;
  /** Resolves when the terminal font is loaded, so xterm.js measures the right cell size. */
  fontsReady(): Promise<unknown>;
  tokens: TokenReader;
  onState(state: TerminalState): void;
}
