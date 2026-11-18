// Test helpers: a fake xterm.js terminal, fake addons and a fake backend for the terminal pane (jsdom cannot render xterm.js).
import type { IDisposable, ITerminalAddon, ITerminalOptions } from "@xterm/xterm";
import { vi } from "vitest";
import type { TerminalConnection, TerminalHandlers } from "../lib/terminal/backend";
import type { FitLike, TerminalDeps, TerminalState, XTerm } from "../lib/terminal/mount";
import type { WebglLike } from "../lib/terminal/renderer";

type Listener<T> = (value: T) => void;

function emitter<T>() {
  const listeners = new Set<Listener<T>>();
  return {
    on(listener: Listener<T>): IDisposable {
      listeners.add(listener);
      return { dispose: vi.fn() };
    },
    emit(value: T) {
      listeners.forEach((l) => l(value));
    },
  };
}

/** Records what the terminal code does to xterm.js. */
export class FakeTerm implements XTerm {
  cols = 80;
  rows = 24;
  readonly written: Uint8Array[] = [];
  readonly addons: ITerminalAddon[] = [];
  host: HTMLElement | null = null;
  focused = false;
  disposed = false;
  keyHandler: ((event: KeyboardEvent) => boolean) | null = null;
  private readonly data = emitter<string>();
  private readonly sizes = emitter<{ cols: number; rows: number }>();

  constructor(readonly options: ITerminalOptions) {}

  open(parent: HTMLElement) {
    this.host = parent;
  }
  loadAddon(addon: ITerminalAddon) {
    this.addons.push(addon);
  }
  /** The terminal code only ever writes bytes. */
  write(data: Uint8Array) {
    this.written.push(data);
  }
  onData = (listener: Listener<string>) => this.data.on(listener);
  onResize = (listener: Listener<{ cols: number; rows: number }>) => this.sizes.on(listener);
  focus() {
    this.focused = true;
  }
  dispose() {
    this.disposed = true;
  }
  attachCustomKeyEventHandler(handler: (event: KeyboardEvent) => boolean) {
    this.keyHandler = handler;
  }
  input(data: string) {
    this.data.emit(data);
  }
  /** What xterm.js does when the fit addon changes the size. */
  resize(cols: number, rows: number) {
    this.cols = cols;
    this.rows = rows;
    this.sizes.emit({ cols, rows });
  }
  /** All written output as text. */
  text(): string {
    const decoder = new TextDecoder();
    return this.written.map((w) => decoder.decode(w)).join("");
  }
}

/** A connection whose calls are recorded. */
export function fakeConnection(id = 1) {
  return {
    id,
    write: vi.fn<TerminalConnection["write"]>(() => Promise.resolve()),
    resize: vi.fn<TerminalConnection["resize"]>(() => Promise.resolve()),
    close: vi.fn<TerminalConnection["close"]>(() => Promise.resolve()),
  };
}

/** Fake dependencies for `mountTerminal`, and what they recorded. */
export function fakeDeps() {
  const terms: FakeTerm[] = [];
  const states: TerminalState[] = [];
  const handlers: TerminalHandlers[] = [];
  const fits: (FitLike & { fit: ReturnType<typeof vi.fn> })[] = [];
  let resizeCallback: (() => void) | null = null;
  const fake = {
    terms,
    states,
    handlers,
    fits,
    connection: fakeConnection(),
    unobserve: vi.fn(),
    webglFails: false,
    open: vi.fn<TerminalDeps["open"]>(),
    openLink: vi.fn<TerminalDeps["openLink"]>(() => Promise.resolve()),
    fontsReady: vi.fn<TerminalDeps["fontsReady"]>(() => Promise.resolve()),
    tokens: (name: string) => (name === "--color-screen" ? "#151a23" : ""),
    /** Simulates the host element changing size. */
    resizeHost: () => resizeCallback?.(),
    deps(onState: (state: TerminalState) => void): TerminalDeps {
      return {
        createTerminal: (options) => {
          const term = new FakeTerm(options);
          terms.push(term);
          return term;
        },
        createFit: () => {
          const fit = { activate: vi.fn(), dispose: vi.fn(), fit: vi.fn() };
          fits.push(fit);
          return fit;
        },
        createLinks: () => ({ activate: vi.fn(), dispose: vi.fn() }),
        createWebgl: () => {
          if (fake.webglFails) throw new Error("WebGL2 is not supported");
          const webgl: WebglLike = {
            activate: vi.fn(),
            dispose: vi.fn(),
            onContextLoss: vi.fn(() => ({ dispose: vi.fn() })),
          };
          return webgl;
        },
        open: (tmuxSession, cols, rows, h) => {
          handlers.push(h);
          return fake.open(tmuxSession, cols, rows, h);
        },
        openLink: fake.openLink,
        observeResize: (_element, onResize) => {
          resizeCallback = onResize;
          return fake.unobserve;
        },
        fontsReady: fake.fontsReady,
        tokens: fake.tokens,
        onState: (state) => {
          states.push(state);
          onState(state);
        },
      };
    },
  };
  fake.open.mockResolvedValue(fake.connection);
  return fake;
}
