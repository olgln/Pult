// Debouncing for terminal resizes: many ResizeObserver callbacks become one fit.

export interface Debounced {
  /** Runs `fn` once `ms` have passed without another call. */
  call(): void;
  /** Drops a pending run. */
  cancel(): void;
}

export function debounce(fn: () => void, ms: number): Debounced {
  let timer: ReturnType<typeof setTimeout> | undefined;
  const cancel = () => {
    clearTimeout(timer);
    timer = undefined;
  };
  return {
    call() {
      cancel();
      timer = setTimeout(() => {
        timer = undefined;
        fn();
      }, ms);
    },
    cancel,
  };
}
