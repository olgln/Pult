<!-- Main pane when no session is selected: a drag strip on top and one line of guidance. -->
<script lang="ts">
  let { hasSessions }: { hasSessions: boolean } = $props();
</script>

<div class="bar" data-tauri-drag-region></div>
<div class="empty">
  <p>
    {hasSessions
      ? "Select a session on the left."
      : "No sessions yet. Start one — pick a project folder."}
  </p>
</div>

<style>
  .bar {
    flex: none;
    height: var(--bar-height);
  }

  .empty {
    flex: 1;
    display: grid;
    place-items: center;
    padding-bottom: var(--bar-height);
    color: var(--color-muted);
  }
</style>
