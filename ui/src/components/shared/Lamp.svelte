<!-- Status lamp: the glyph and colour of a session's state; a waiting lamp glows more the longer it waits. -->
<script lang="ts">
  import { lampVariant } from "../../lib/sessions/model/lamp";
  import { statusLabel, type Status } from "../../lib/sessions/model/status";

  let {
    status,
    glow = 0,
    detail = null,
    unknown = false,
  }: {
    status: Status;
    /** 0..1, only used by the waiting lamp (see `glowLevel`). */
    glow?: number;
    /** Extra text for the tooltip, e.g. the error message. */
    detail?: string | null;
    /** Pult could not tell whether the session runs: a dashed circle instead of the status. */
    unknown?: boolean;
  } = $props();

  const variant = $derived(unknown ? "unknown" : lampVariant(status));
  const label = $derived(unknown ? "Status unknown" : statusLabel(status));
</script>

<span
  class={`lamp lamp--${variant}`}
  role="img"
  aria-label={label}
  title={detail ? `${label}: ${detail}` : label}
  style:--glow={glow}
></span>

<style>
  .lamp {
    position: relative;
    flex: none;
    width: var(--lamp-size);
    height: var(--lamp-size);
  }

  /* Needs you: amber disc with a breathing glow whose size and depth grow with --glow. */
  .lamp--wait {
    border-radius: 50%;
    background: var(--color-amber);
  }

  .lamp--wait::after {
    content: "";
    position: absolute;
    inset: calc(-3px - 6px * var(--glow));
    border-radius: 50%;
    background: radial-gradient(
      circle,
      var(--color-amber-glow),
      var(--color-amber-glow-edge) 70%
    );
    animation: breathe var(--breath-period) ease-in-out infinite;
  }

  /* Working: a faint ring with a turning cobalt arc. */
  .lamp--work {
    border-radius: 50%;
    border: 2px solid var(--color-cobalt-track);
  }

  .lamp--work::after {
    content: "";
    position: absolute;
    inset: -2px;
    border-radius: 50%;
    border: 2px solid transparent;
    border-top-color: var(--color-cobalt);
    border-right-color: var(--color-cobalt);
    animation: spin var(--spin-period) linear infinite;
  }

  /* Done: a lemon disc with a dark check, steady (no glow), so it stands out from idle. */
  .lamp--done {
    border-radius: 50%;
    background: var(--color-done);
  }

  .lamp--done::before {
    content: "";
    position: absolute;
    left: 4px;
    top: 2px;
    width: 3px;
    height: 6px;
    border: solid var(--color-graphite);
    border-width: 0 2px 2px 0;
    transform: rotate(40deg);
  }

  /* Idle: a quiet mint dot. */
  .lamp--idle::before {
    content: "";
    position: absolute;
    inset: 3px;
    border-radius: 50%;
    background: var(--color-mint);
    opacity: 0.8;
  }

  /* Error: a red triangle. */
  .lamp--error::before {
    content: "";
    position: absolute;
    left: 0;
    top: 1px;
    border-left: 6px solid transparent;
    border-right: 6px solid transparent;
    border-bottom: 10px solid var(--color-signal);
  }

  /* Not running: a hollow grey circle. */
  .lamp--off {
    width: 10px;
    height: 10px;
    margin: 1px;
    border-radius: 50%;
    border: 1.5px solid var(--color-off);
  }

  /* Unknown: a dashed grey circle, neither running nor stopped. */
  .lamp--unknown {
    width: 10px;
    height: 10px;
    margin: 1px;
    border-radius: 50%;
    border: 1.5px dashed var(--color-off);
  }

  @keyframes spin {
    to {
      transform: rotate(360deg);
    }
  }

  /* The trough gets deeper as --glow grows: a fresh wait barely moves, a long one breathes. */
  @keyframes breathe {
    0%,
    100% {
      opacity: calc(0.85 - 0.5 * var(--glow));
      transform: scale(calc(0.95 - 0.1 * var(--glow)));
    }
    50% {
      opacity: 1;
      transform: scale(1);
    }
  }

  @media (prefers-reduced-motion: reduce) {
    .lamp--work::after,
    .lamp--wait::after {
      animation: none;
    }
  }
</style>
