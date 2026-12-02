// Keyboard shortcuts of the window: matches ⌘-letter, ⌘, and ⌘-digit key presses.

type KeyPress = Pick<KeyboardEvent, "key" | "code" | "metaKey" | "ctrlKey" | "altKey" | "shiftKey">;

/** ⌘ and no other modifier: ⌘⇧1 is not ⌘1. */
const commandOnly = (event: KeyPress) =>
  event.metaKey && !event.ctrlKey && !event.altKey && !event.shiftKey;

/** A key that types something other than printable ASCII, e.g. a Cyrillic letter. */
const nonLatin = (key: string) => !/^[\x20-\x7e]$/.test(key);

/** The physical key of a letter or of the comma (`KeyK`, `Comma`). */
const keyCode = (letter: string) => (letter === "," ? "Comma" : `Key${letter.toUpperCase()}`);

/**
 * True for ⌘ + `letter` (a letter or ",") with no other modifier, e.g. `isCommand(event, "k")`
 * for ⌘K. With a non-Latin layout the key's position counts (⌘K on a Russian layout types "л").
 */
export function isCommand(event: KeyPress, letter: string): boolean {
  if (!commandOnly(event)) return false;
  const key = event.key.toLowerCase();
  return key === letter || (nonLatin(key) && event.code === keyCode(letter));
}

/**
 * The digit of ⌘0 … ⌘9 with no other modifier, or null. The digit key's position counts
 * when the layout types something else there (AZERTY types "&" for 1).
 */
export function commandDigit(event: KeyPress): number | null {
  if (!commandOnly(event)) return null;
  const digit = /^[0-9]$/.test(event.key) ? event.key : /^Digit([0-9])$/.exec(event.code)?.[1];
  return digit === undefined ? null : Number(digit);
}

/**
 * - `new`: ⌘N, the "New session" dialog;
 * - `search`: ⌘K, the search field;
 * - `settings`: ⌘, (comma), the settings dialog;
 * - `row`: ⌘1 … ⌘9, the row at `index` (0-based) in the order the sidebar shows;
 * - `waiting`: ⌘0, the session that has waited longest.
 */
export type Shortcut =
  | { kind: "new" }
  | { kind: "search" }
  | { kind: "settings" }
  | { kind: "row"; index: number }
  | { kind: "waiting" };

/** The window shortcut this key press is, or null. */
export function appShortcut(event: KeyPress): Shortcut | null {
  if (isCommand(event, "n")) return { kind: "new" };
  if (isCommand(event, "k")) return { kind: "search" };
  if (isCommand(event, ",")) return { kind: "settings" };
  const digit = commandDigit(event);
  if (digit === null) return null;
  return digit === 0 ? { kind: "waiting" } : { kind: "row", index: digit - 1 };
}
