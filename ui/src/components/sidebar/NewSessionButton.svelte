<!-- The "New session" button at the foot of the sidebar; ⌘N presses it. Disabled until a handler is given. -->
<script lang="ts">
  import Kbd from "../shared/Kbd.svelte";
  import { isCommand } from "../../lib/ui/shortcuts";

  let { onnew }: { onnew?: () => void } = $props();

  function onkeydown(event: KeyboardEvent) {
    if (!onnew || !isCommand(event, "n")) return;
    event.preventDefault();
    onnew();
  }
</script>

<svelte:window {onkeydown} />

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
