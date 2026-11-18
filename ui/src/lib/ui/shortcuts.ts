// Keyboard shortcuts: matches ⌘-letter key presses.

type KeyPress = Pick<KeyboardEvent, "key" | "metaKey" | "ctrlKey" | "altKey" | "shiftKey">;

/** True for ⌘ + `letter` with no other modifier, e.g. `isCommand(event, "k")` for ⌘K. */
export function isCommand(event: KeyPress, letter: string): boolean {
  return (
    event.metaKey &&
    !event.ctrlKey &&
    !event.altKey &&
    !event.shiftKey &&
    event.key.toLowerCase() === letter
  );
}
