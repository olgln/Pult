<!-- The quiet "Settings" button at the very foot of the sidebar, with its ⌘, hint (the shortcut is wired in `App.svelte`). -->
<script lang="ts">
  import Kbd from "../shared/Kbd.svelte";

  let { onsettings }: { onsettings: () => void } = $props();
</script>

<button type="button" class="settings" onclick={() => onsettings()}>
  Settings
  <Kbd keys="⌘," />
</button>

<style>
  .settings {
    flex: none;
    display: flex;
    justify-content: space-between;
    align-items: center;
    margin: calc(-1 * var(--space-1)) var(--space-3) 10px;
    padding: 3px 10px;
    border-radius: var(--radius-row);
    font-size: var(--text-sm);
    color: var(--color-muted);
  }

  .settings:hover {
    background: var(--color-hover);
    color: inherit;
  }
</style>
