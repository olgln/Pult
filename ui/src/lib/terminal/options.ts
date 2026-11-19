// xterm.js options: font and colours from the design tokens, and the macOS key and mouse choices.
import type { ITerminalOptions, ITheme } from "@xterm/xterm";

/** Reads a CSS custom property, e.g. `--color-screen`; "" when it is not set. */
export type TokenReader = (name: string) => string;

/** Theme keys of xterm.js and the tokens they come from (`ui/src/styles/tokens.css`). */
export const THEME_TOKENS: Readonly<Partial<Record<keyof ITheme, string>>> = {
  background: "--color-screen",
  foreground: "--color-terminal-text",
  cursor: "--terminal-cursor",
  cursorAccent: "--color-screen",
  selectionBackground: "--terminal-selection",
  black: "--ansi-black",
  red: "--ansi-red",
  green: "--ansi-green",
  yellow: "--ansi-yellow",
  blue: "--ansi-blue",
  magenta: "--ansi-magenta",
  cyan: "--ansi-cyan",
  white: "--ansi-white",
  brightBlack: "--ansi-bright-black",
  brightRed: "--ansi-bright-red",
  brightGreen: "--ansi-bright-green",
  brightYellow: "--ansi-bright-yellow",
  brightBlue: "--ansi-bright-blue",
  brightMagenta: "--ansi-bright-magenta",
  brightCyan: "--ansi-bright-cyan",
  brightWhite: "--ansi-bright-white",
};

/** Used when a token is missing (never in the app, where tokens.css is loaded first). */
export const DEFAULT_FONT_SIZE = 13;
export const DEFAULT_LINE_HEIGHT = 1.2;

export function terminalTheme(read: TokenReader): ITheme {
  const theme: Record<string, string> = {};
  for (const [key, token] of Object.entries(THEME_TOKENS)) {
    const value = read(token).trim();
    // A missing token leaves xterm.js's default for that colour.
    if (value) theme[key] = value;
  }
  return theme;
}

function positive(text: string): number | null {
  const value = Number.parseFloat(text);
  return Number.isFinite(value) && value > 0 ? value : null;
}

/** `optionIsMeta`: the "Option key is Meta in the terminal" setting. */
export function terminalOptions(read: TokenReader, optionIsMeta = true): ITerminalOptions {
  return {
    fontFamily: read("--font-mono").trim() || "monospace",
    fontSize: positive(read("--text-md")) ?? DEFAULT_FONT_SIZE,
    lineHeight: positive(read("--leading-terminal")) ?? DEFAULT_LINE_HEIGHT,
    theme: terminalTheme(read),
    // Option is Meta: Option+Enter, Option+arrows, Option+letter reach Claude Code and tmux
    // as ESC-prefixed keys. The cost: Option no longer types special characters here.
    macOptionIsMeta: optionIsMeta,
    // tmux has the mouse (`mouse on`): a plain drag selects in tmux (copied with pbcopy on
    // release) or in Claude Code. Option-drag selects in xterm.js instead, copied with ⌘C.
    macOptionClickForcesSelection: true,
    // Option-click must not turn into arrow keys sent to the program.
    altClickMovesCursor: false,
    rightClickSelectsWord: false,
    // tmux keeps the history (scroll with the mouse wheel); a second scrollback here would
    // only show stale screens.
    scrollback: 0,
    drawBoldTextInBrightColors: false,
    allowProposedApi: false,
  };
}

/** Reads tokens from the document's computed style. */
export function documentTokens(root: Element = document.documentElement): TokenReader {
  const style = getComputedStyle(root);
  return (name) => style.getPropertyValue(name);
}
