// Keeps keyboard focus inside a modal dialog: Tab and Shift+Tab wrap around its focusable elements.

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
