<!-- The terminal area while no terminal is shown for the selected session: opening, why not, a failure, or an "Open session" offer. -->
<script lang="ts">
  import type { PaneNote } from "../../lib/sessions/open/pane";

  let { note, onaction }: { note: PaneNote; onaction: () => void } = $props();
</script>

<section class="screen" aria-label="Terminal">
  <div class="note" class:warn={note.tone === "warn"} role={note.role ?? undefined}>
    <p>{note.text}</p>
    {#if note.detail}<p class="detail">{note.detail}</p>{/if}
  </div>
  {#if note.action}
    <button type="button" onclick={onaction}>{note.action}</button>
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
    color: var(--color-muted);
  }

  .warn {
    color: var(--color-amber);
  }

  .detail {
    font-size: var(--text-sm);
  }

  button {
    margin-top: var(--space-3);
    padding: 5px 10px;
    border-radius: var(--radius-button);
    background: var(--color-panel);
    color: var(--color-text);
    font: var(--text-sm) var(--font-ui);
  }
</style>
