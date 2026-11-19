<!-- The "New session" button at the foot of the sidebar, with its ⌘N hint (the shortcut is wired in `App.svelte`). Disabled until a handler is given. -->
<script lang="ts">
  import Kbd from "../shared/Kbd.svelte";

  let { onnew }: { onnew?: () => void } = $props();
</script>

<button
  type="button"
  class="new"
  disabled={!onnew}
  title={onnew ? undefined : "Starting sessions is not available yet"}
  onclick={() => onnew?.()}
>
  <span class="label"><span class="plus" aria-hidden="true">+</span>New session</span>
  <Kbd keys="⌘N" />
</button>

<style>
  .new {
    flex: none;
    display: flex;
    justify-content: space-between;
    align-items: center;
    margin: var(--space-2) var(--space-3) 14px;
    padding: 9px 10px;
    border-radius: var(--radius-card);
    border: 1px dashed var(--color-dashed);
  }

  .new:not(:disabled):hover {
    background: var(--color-hover);
  }

  .new:disabled .label {
    color: var(--color-muted);
  }

  .plus {
    margin-right: var(--space-2);
    color: var(--color-cobalt);
    font-weight: var(--weight-semibold);
  }
</style>
