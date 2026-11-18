<!-- Main pane when no session is selected: a drag strip on top and one line of guidance (none while the list loads). -->
<script lang="ts">
  import type { ListState } from "../../lib/sessions/list/list.svelte";

  let { hasSessions, listState = "ready" }: { hasSessions: boolean; listState?: ListState } =
    $props();

  const message = $derived.by(() => {
    switch (listState) {
      case "loading":
        return null;
      case "unavailable":
        return "The session list is not available here. Open Pult as the desktop app.";
      case "ready":
        return hasSessions
          ? "Select a session on the left."
          : "No sessions yet. Start one — pick a project folder.";
    }
  });
</script>

<div class="bar" data-tauri-drag-region></div>
<div class="empty">
  {#if message}<p>{message}</p>{/if}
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
