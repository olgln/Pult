<!-- The buttons at the foot of the "New session" dialog: Cancel, and Start (the form's submit button), busy while starting. -->
<script lang="ts">
  let {
    ready,
    busy,
    oncancel,
  }: {
    /** A folder is chosen and the options are usable. */
    ready: boolean;
    /** A start is running. */
    busy: boolean;
    oncancel: () => void;
  } = $props();
</script>

<div class="actions">
  <button type="button" class="button button-secondary" onclick={oncancel}>Cancel</button>
  <button type="submit" class="button button-primary" disabled={!ready || busy} aria-busy={busy}>
    {busy ? "Starting…" : "Start"}
  </button>
</div>

<style>
  .actions {
    display: flex;
    justify-content: flex-end;
    gap: var(--space-2);
    margin-top: var(--space-4);
  }
</style>
