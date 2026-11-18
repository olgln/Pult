<!-- The notes above the "New session" buttons, announced politely: why the launch options cannot be split, their warnings, and why the last start failed. -->
<script lang="ts">
  import type { SplitArgs } from "../../lib/sessions/new/args";
  import type { LaunchWarning } from "../../lib/sessions/new/warnings";

  let {
    split,
    warnings,
    message,
  }: { split: SplitArgs; warnings: LaunchWarning[]; message: string | null } = $props();
</script>

<div class="notes" aria-live="polite">
  {#if !split.ok}<p class="warn">{split.error}</p>{/if}
  {#each warnings as warning (warning.text)}<p class="warn">{warning.text}</p>{/each}
  {#if message}<p class="warn" role="alert">{message}</p>{/if}
</div>

<style>
  .notes {
    margin-top: var(--space-2);
    font-size: var(--text-sm);
  }

  .warn {
    margin-top: var(--space-1);
    color: var(--color-amber);
  }
</style>
