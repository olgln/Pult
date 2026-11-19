// Keyboard focus: kept inside a modal dialog (Tab and Shift+Tab wrap around), and handed back to the terminal on screen.

const FOCUSABLE = "button, input, select, textarea, a[href], [tabindex]";

/** The elements of `root` that Tab reaches, in document order. */
export function tabStops(root: HTMLElement): HTMLElement[] {
  return [...root.querySelectorAll<HTMLElement>(FOCUSABLE)].filter(
    (e) => !e.matches(":disabled") && e.tabIndex >= 0,
  );
}

/**
 * On Tab from the last stop (or Shift+Tab from the first, or from outside `root`), moves
 * focus to the other end instead of leaving `root`. Other keys and inner moves are left alone.
 */
export function trapTab(event: KeyboardEvent, root: HTMLElement): void {
  if (event.key !== "Tab") return;
  const stops = tabStops(root);
  if (stops.length === 0) {
    event.preventDefault();
    return;
  }
  const first = stops[0]!;
  const last = stops.at(-1)!;
  const active = document.activeElement;
  const inside = root.contains(active);
  if (event.shiftKey && (!inside || active === first)) {
    event.preventDefault();
    last.focus();
  } else if (!event.shiftKey && (!inside || active === last)) {
    event.preventDefault();
    first.focus();
  }
}

/** Marks the terminal on screen (`Terminal.svelte`); hidden pooled terminals lack it. */
const SHOWN_TERMINAL = "data-terminal-shown";

/**
 * Gives the keyboard to the terminal on screen (xterm.js reads keys through its hidden
 * textarea). False when no terminal is shown, or it is not open yet.
 */
export function focusTerminal(root: ParentNode = document): boolean {
  const input = root.querySelector<HTMLElement>(`[${SHOWN_TERMINAL}] textarea`);
  input?.focus();
  return input !== null;
}
