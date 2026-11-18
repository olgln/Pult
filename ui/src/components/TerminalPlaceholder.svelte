<!-- The terminal area of the selected session. Holds a note until the real terminal is connected. -->
<script lang="ts">
  import { placeNote, type Session } from "../lib/session";

  let { session }: { session: Session } = $props();

  const note = $derived(placeNote(session.place));
</script>

<section class="screen" aria-label="Terminal">
  {#if note}
    <p class="note">{note}</p>
  {:else}
    <p class="hint">The terminal is not connected yet.</p>
  {/if}
  {#if session.error}
    <p class="error">{session.error}</p>
  {/if}
</section>

<style>
  .screen {
    flex: 1;
    min-height: 0;
    padding: 14px var(--space-5);
    overflow: hidden;
    background: var(--color-screen);
    font: var(--text-md) / var(--leading-mono) var(--font-mono);
    color: var(--color-terminal-text);
  }

  .hint {
    color: var(--color-muted);
  }

  .note {
    color: var(--color-amber);
  }

  .error {
    color: var(--color-signal);
  }
</style>
