// Whether to show the rows' ⌘-digits: ⌘ held on its own for a moment, so a quick ⌘C or ⌘1 does not flash them.

/** How long ⌘ is held before the hints appear. */
export const HINT_DELAY_MS = 400;

export class ShortcutHints {
  shown = $state(false);

  /** Create it while a component initialises; it listens to the window while that lives. */
  constructor(delayMs = HINT_DELAY_MS) {
    $effect(() => {
      let timer: ReturnType<typeof setTimeout> | undefined;
      const cancel = () => {
        clearTimeout(timer);
        timer = undefined;
      };
      const hide = () => {
        cancel();
        this.shown = false;
      };
      const onKeyDown = (event: KeyboardEvent) => {
        if (!event.metaKey) hide();
        else if (event.key !== "Meta" || event.ctrlKey || event.altKey || event.shiftKey) cancel();
        else if (timer === undefined && !this.shown) {
          timer = setTimeout(() => {
            timer = undefined;
            this.shown = true;
          }, delayMs);
        }
      };
      // macOS sends no keyup for other keys while ⌘ is down, but it does for ⌘ itself.
      const onKeyUp = (event: KeyboardEvent) => {
        if (event.key === "Meta" || !event.metaKey) hide();
      };
      window.addEventListener("keydown", onKeyDown);
      window.addEventListener("keyup", onKeyUp);
      // ⌘Tab to another app: the keyup goes there.
      window.addEventListener("blur", hide);
      return () => {
        cancel();
        window.removeEventListener("keydown", onKeyDown);
        window.removeEventListener("keyup", onKeyUp);
        window.removeEventListener("blur", hide);
      };
    });
  }
}
