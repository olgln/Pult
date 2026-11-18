<!-- A keyboard shortcut hint such as ⌘K beside a control; hidden from assistive technology, which gets the control's own name. -->
<script lang="ts">
  let { keys }: { keys: string } = $props();
</script>

<kbd aria-hidden="true">{keys}</kbd>

<style>
  kbd {
    font: inherit;
    font-size: var(--text-sm);
    color: var(--color-muted);
  }
</style>
