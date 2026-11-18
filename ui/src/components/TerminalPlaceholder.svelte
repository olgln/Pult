<!-- The terminal area of a session that cannot be opened in this window: says why. -->
<script lang="ts">
  import { placeNote, type Session } from "../lib/sessions/session";

  let { session }: { session: Session } = $props();

  const note = $derived(placeNote(session) ?? "This session cannot be shown here.");
</script>

<section class="screen" aria-label="Terminal">
  <p class="note">{note}</p>
</section>

<style>
  .screen {
    flex: 1;
    min-height: 0;
    padding: 14px var(--space-5);
    overflow: hidden;
    background: var(--color-screen);
    font: var(--text-md) / var(--leading-mono) var(--font-mono);
  }

  .note {
    color: var(--color-amber);
  }
</style>
