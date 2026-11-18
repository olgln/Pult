// The real dependencies of the terminal: xterm.js and its addons, the Rust backend, ResizeObserver, document fonts and tokens.
import { FitAddon } from "@xterm/addon-fit";
import { WebLinksAddon } from "@xterm/addon-web-links";
import { WebglAddon } from "@xterm/addon-webgl";
import { Terminal } from "@xterm/xterm";
import { openLink, openTerminal } from "../backend/terminal";
import type { TerminalDeps, TerminalState } from "./deps";
import { DEFAULT_FONT_SIZE, documentTokens, type TokenReader } from "./options";

/** Loads the regular and bold faces of the terminal font before xterm.js measures cells. */
export function loadFonts(fonts: FontFaceSet | undefined, tokens: TokenReader): Promise<unknown> {
  if (!fonts) return Promise.resolve();
  const family = tokens("--font-mono").trim() || "monospace";
  const size = `${DEFAULT_FONT_SIZE}px`;
  return Promise.all([fonts.load(`${size} ${family}`), fonts.load(`bold ${size} ${family}`)]);
}

export function observeResize(element: HTMLElement, onResize: () => void): () => void {
  const observer = new ResizeObserver(() => onResize());
  observer.observe(element);
  return () => observer.disconnect();
}

export function defaultDeps(onState: (state: TerminalState) => void): TerminalDeps {
  const tokens = documentTokens();
  return {
    createTerminal: (options) => new Terminal(options),
    createFit: () => new FitAddon(),
    createLinks: (activate) => new WebLinksAddon(activate),
    createWebgl: () => new WebglAddon(),
    open: openTerminal,
    openLink,
    observeResize,
    // `document.fonts` is missing only outside a browser (tests).
    fontsReady: () => loadFonts(document.fonts as FontFaceSet | undefined, tokens),
    tokens,
    onState,
  };
}
