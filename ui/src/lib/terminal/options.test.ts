// Tests for the xterm.js options: tokens to theme and font, macOS choices, fallbacks.
import { describe, expect, it } from "vitest";
import {
  DEFAULT_FONT_SIZE,
  DEFAULT_LINE_HEIGHT,
  THEME_TOKENS,
  documentTokens,
  terminalOptions,
  terminalTheme,
} from "./options";

const tokens: Record<string, string> = {
  "--font-mono": ' "JetBrains Mono", Menlo, monospace',
  "--text-md": "13px",
  "--leading-terminal": "1.2",
  "--color-screen": " #151a23",
  "--color-terminal-text": "#c9d2e0",
  "--ansi-red": "#f0605d",
};
const read = (name: string) => tokens[name] ?? "";

describe("terminalTheme", () => {
  it("takes every colour from its token and skips missing ones", () => {
    const theme = terminalTheme(read);
    expect(theme.background).toBe("#151a23");
    expect(theme.cursorAccent).toBe("#151a23");
    expect(theme.foreground).toBe("#c9d2e0");
    expect(theme.red).toBe("#f0605d");
    expect("blue" in theme).toBe(false);
  });

  it("maps all 16 ANSI colours", () => {
    const ansi = Object.keys(THEME_TOKENS).filter((k) => /^(bright)?(black|red|green|yellow|blue|magenta|cyan|white)$/i.test(k));
    expect(ansi).toHaveLength(16);
  });
});

describe("terminalOptions", () => {
  it("uses the font tokens and the macOS key and mouse choices", () => {
    const o = terminalOptions(read);
    expect(o.fontFamily).toBe('"JetBrains Mono", Menlo, monospace');
    expect(o.fontSize).toBe(13);
    expect(o.lineHeight).toBe(1.2);
    expect(o.macOptionIsMeta).toBe(true);
    expect(o.macOptionClickForcesSelection).toBe(true);
    expect(o.altClickMovesCursor).toBe(false);
    expect(o.scrollback).toBe(0);
    expect(o.theme?.background).toBe("#151a23");
  });

  it("lets Option type characters when it is not Meta", () => {
    expect(terminalOptions(read, false).macOptionIsMeta).toBe(false);
    expect(terminalOptions(read, true).macOptionIsMeta).toBe(true);
  });

  it("falls back when tokens are missing or broken", () => {
    const o = terminalOptions((name) => (name === "--text-md" ? "-4px" : ""));
    expect(o.fontFamily).toBe("monospace");
    expect(o.fontSize).toBe(DEFAULT_FONT_SIZE);
    expect(o.lineHeight).toBe(DEFAULT_LINE_HEIGHT);
  });
});

describe("documentTokens", () => {
  it("reads custom properties from the computed style", () => {
    document.documentElement.style.setProperty("--pult-test", "42px");
    expect(documentTokens()("--pult-test").trim()).toBe("42px");
    expect(documentTokens(document.body)("--missing")).toBe("");
    document.documentElement.style.removeProperty("--pult-test");
  });
});
