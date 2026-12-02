<!-- The "Launch options" field of the "New session" dialog: extra arguments for claude, typed as on a command line. -->
<script lang="ts">
  let { value = $bindable(""), oninput }: { value?: string; oninput: () => void } = $props();

  const uid = $props.id();
</script>

<label class="field-label" for="{uid}-options">Launch options</label>
<input
  id="{uid}-options"
  class="options"
  type="text"
  placeholder="e.g. --model opus"
  autocomplete="off"
  autocapitalize="off"
  spellcheck="false"
  bind:value
  {oninput}
/>

<style>
  .options {
    width: 100%;
    padding: 7px 10px;
    border: 0;
    border-radius: var(--radius-row);
    background: var(--color-panel);
    font: var(--text-md) var(--font-mono);
  }
</style>
