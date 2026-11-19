<!-- The search field above the session list: ⌘K focuses it (through `focus`), Esc clears it and gives the keyboard back to the terminal. -->
<script lang="ts">
  import Kbd from "../shared/Kbd.svelte";
  import { focusTerminal } from "../../lib/ui/focus";

  let { query = $bindable("") }: { query?: string } = $props();

  let input: HTMLInputElement;

  /** Takes the keyboard with the text selected, ready to be typed over. */
  export function focus(): void {
    input.focus();
    input.select();
  }

  function onkeydown(event: KeyboardEvent) {
    if (event.key !== "Escape" || event.isComposing) return;
    event.preventDefault();
    query = "";
    if (!focusTerminal()) input.blur();
  }
</script>

<label class="search">
  <span class="visually-hidden">Search sessions</span>
  <input
    bind:this={input}
    bind:value={query}
    {onkeydown}
    type="search"
    placeholder="Search sessions"
    autocomplete="off"
    spellcheck="false"
  />
  <Kbd keys="⌘K" />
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
  }

  input::-webkit-search-cancel-button {
    display: none;
  }
</style>
