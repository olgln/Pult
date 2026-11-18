// The current time as reactive state, advanced on a fixed period while the owning component lives.

export class Clock {
  now = $state(Date.now());

  /** Create it while a component initialises; it stops ticking when the component goes. */
  constructor(periodMs: number) {
    $effect(() => {
      const timer = setInterval(() => (this.now = Date.now()), periodMs);
      return () => clearInterval(timer);
    });
  }
}
