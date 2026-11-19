<!-- The buttons at the foot of a dialog: Cancel, and the form's submit button ("Start" unless named otherwise), busy while it runs. -->
<script lang="ts">
  let {
    ready,
    busy,
    oncancel,
    label = "Start",
    busyLabel = "Starting…",
  }: {
    /** The form can be submitted (e.g. a folder is chosen and the options are usable). */
    ready: boolean;
    /** The submit is running. */
    busy: boolean;
    oncancel: () => void;
    /** The submit button's text, and its text while busy. */
    label?: string;
    busyLabel?: string;
  } = $props();
</script>

<div class="actions">
  <button type="button" class="button button-secondary" onclick={oncancel}>Cancel</button>
  <button type="submit" class="button button-primary" disabled={!ready || busy} aria-busy={busy}>
    {busy ? busyLabel : label}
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
