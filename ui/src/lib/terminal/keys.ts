// macOS keys in the terminal: what xterm.js handles, what goes to the app, what we send ourselves.

/** The parts of a keyboard event the decision needs. */
export type KeyEventLike = Pick<
  KeyboardEvent,
  "type" | "key" | "metaKey" | "ctrlKey" | "altKey" | "shiftKey" | "isComposing"
>;

/**
 * - `xterm`: xterm.js encodes the key (letters, Ctrl, Option as Meta, Esc, arrows, IME).
 * - `app`: xterm.js ignores it; it reaches the app shortcuts (⌘K, ⌘N, ⌘0 … ⌘9) and the
 *   macOS menu (⌘C copies an xterm.js selection, ⌘V pastes as bracketed paste, ⌘Q, ⌘W).
 * - `send`: we write this sequence instead (on keydown only).
 */
export type KeyAction = { kind: "xterm" } | { kind: "app" } | { kind: "send"; data: string };

/**
 * Shift+Enter: ESC + CR, the same as Option+Enter; Claude Code reads it as "new line"
 * (what its `/terminal-setup` configures for VS Code).
 */
export const SHIFT_ENTER = "\x1b\r";

/** ⌘ + key sequences of macOS terminals: line start, line end, delete to line start. */
export const COMMAND_KEYS: Readonly<Record<string, string>> = {
  ArrowLeft: "\x01",
  ArrowRight: "\x05",
  Backspace: "\x15",
};

const XTERM: KeyAction = { kind: "xterm" };
const APP: KeyAction = { kind: "app" };

export function keyAction(event: KeyEventLike): KeyAction {
  // Never interfere with an input method composing text.
  if (event.isComposing) return XTERM;
  const { key, metaKey, ctrlKey, altKey, shiftKey } = event;
  if (metaKey) {
    const sequence = COMMAND_KEYS[key];
    if (sequence !== undefined && !ctrlKey && !altKey && !shiftKey) {
      return { kind: "send", data: sequence };
    }
    // ⌘A selects all of the terminal (xterm.js); every other ⌘ key belongs to the app.
    return key === "a" && !ctrlKey && !altKey && !shiftKey ? XTERM : APP;
  }
  if (key === "Enter" && shiftKey && !ctrlKey && !altKey) {
    return { kind: "send", data: SHIFT_ENTER };
  }
  return XTERM;
}

/**
 * The handler for `attachCustomKeyEventHandler`: true lets xterm.js handle the event, false
 * makes it skip the event (which then bubbles to the window and the menu). A `send` key is
 * written through `term.input` on keydown, and its keypress/keyup are swallowed so xterm.js
 * does not also send a plain Enter.
 */
export function keyHandler(term: {
  input(data: string, wasUserInput?: boolean): void;
}): (event: KeyboardEvent) => boolean {
  return (event) => {
    const action = keyAction(event);
    if (action.kind === "send") {
      if (event.type === "keydown") {
        event.preventDefault();
        term.input(action.data, true);
      }
      return false;
    }
    return action.kind === "xterm";
  };
}
