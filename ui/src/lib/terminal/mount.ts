// Connects an xterm.js terminal in a host element to a PTY on the Rust side, keeps its size in sync, and tears it down.
import type { ITerminalAddon, ITerminalOptions, Terminal } from "@xterm/xterm";
import type { TerminalConnection, TerminalHandlers } from "./backend";
import { debounce } from "./debounce";
import { keyHandler } from "./keys";
import { linkActivator } from "./links";
import { terminalOptions, type TokenReader } from "./options";
import { loadRenderer, type Renderer, type WebglLike } from "./renderer";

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
>;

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

/** Window drags fire many resize callbacks; the PTY is resized once they pause. */
export const RESIZE_DEBOUNCE_MS = 50;

const ignore = () => undefined;

export function errorText(error: unknown): string {
  return error instanceof Error ? error.message : String(error);
}

/** A mounted terminal: shown again after being hidden, or torn down. */
export interface MountedTerminal {
  /** Refits to the host (its size may have changed while hidden) and takes keyboard focus. */
  show(): void;
  /** Detaches the tmux client (the session keeps running) and disposes xterm.js. */
  dispose(): void;
}

/** Starts a terminal in `host` attached to the tmux session `tmuxSession`. */
export function mountTerminal(
  host: HTMLElement,
  tmuxSession: string,
  deps: TerminalDeps,
): MountedTerminal {
  let disposed = false;
  let exited = false;
  let connection: TerminalConnection | null = null;
  let term: XTerm | null = null;
  let fitter: FitLike | null = null;
  let stopObserving = ignore;

  const onExit = () => {
    exited = true;
    if (disposed) return;
    connection?.close().catch(ignore);
    deps.onState({ kind: "detached" });
  };

  const start = async (): Promise<void> => {
    await deps.fontsReady().catch(ignore);
    if (disposed) return;

    const activate = linkActivator(deps.openLink);
    const t = deps.createTerminal({
      ...terminalOptions(deps.tokens),
      // OSC 8 hyperlinks follow the same rule as detected links.
      linkHandler: { activate, allowNonHttpProtocols: false },
    });
    term = t;
    const fit = deps.createFit();
    fitter = fit;
    t.loadAddon(fit);
    t.loadAddon(deps.createLinks(activate));
    t.attachCustomKeyEventHandler(keyHandler(t));
    t.open(host);
    const renderer = loadRenderer(t, deps.createWebgl);
    fit.fit();

    const refit = debounce(() => fit.fit(), RESIZE_DEBOUNCE_MS);
    const unobserve = deps.observeResize(host, refit.call);
    stopObserving = () => {
      unobserve();
      refit.cancel();
    };
    // Typing before the PTY is open is dropped; sizes are sent once it is open.
    t.onData((data) => connection?.write(data).catch(ignore));
    t.onResize(({ cols, rows }) => connection?.resize(cols, rows).catch(ignore));

    const { cols, rows } = t;
    let opened: TerminalConnection;
    try {
      opened = await deps.open(tmuxSession, cols, rows, {
        onData: (bytes) => {
          if (!disposed) t.write(bytes);
        },
        onExit,
      });
    } catch (error) {
      if (!disposed) deps.onState({ kind: "failed", message: errorText(error) });
      return;
    }
    if (disposed || exited) {
      opened.close().catch(ignore);
      return;
    }
    connection = opened;
    if (t.cols !== cols || t.rows !== rows) opened.resize(t.cols, t.rows).catch(ignore);
    deps.onState({ kind: "ready", renderer });
    t.focus();
  };

  void start();

  return {
    show: () => {
      // Nothing to show until the fonts are loaded and xterm.js is open.
      if (!term || !fitter || disposed) return;
      fitter.fit();
      term.focus();
    },
    dispose: () => {
      disposed = true;
      stopObserving();
      connection?.close().catch(ignore);
      term?.dispose();
    },
  };
}
