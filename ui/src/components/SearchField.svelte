<!-- The search field above the session list; ⌘K focuses it. -->
<script lang="ts">
  import { isCommand } from "../lib/shortcuts";

  let { query = $bindable("") }: { query?: string } = $props();

  let input: HTMLInputElement;

  function onkeydown(event: KeyboardEvent) {
    if (!isCommand(event, "k")) return;
    event.preventDefault();
    input.focus();
    input.select();
  }
</script>

<svelte:window {onkeydown} />

<label class="search">
  <span class="visually-hidden">Search sessions</span>
  <input
    bind:this={input}
    bind:value={query}
    type="search"
    placeholder="Search sessions"
    autocomplete="off"
    spellcheck="false"
  />
  <kbd aria-hidden="true">⌘K</kbd>
</label>

<style>
  .search {
    flex: none;
    display: flex;
    align-items: center;
    margin: 0 var(--space-3) 10px;
    padding: 0 10px;
    border-radius: var(--radius-row);
    background: var(--color-panel);
  }

  .search:focus-within {
    outline: var(--focus-ring);
    outline-offset: 1px;
  }

  input {
    flex: 1;
    min-width: 0;
    padding: 7px 0;
    border: 0;
    outline: none;
    background: none;
    user-select: text;
    -webkit-user-select: text;
  }

  input::placeholder {
    color: var(--color-muted);
  }

  input::-webkit-search-cancel-button {
    display: none;
  }

  kbd {
    font: inherit;
    font-size: var(--text-sm);
    color: var(--color-muted);
  }
</style>
