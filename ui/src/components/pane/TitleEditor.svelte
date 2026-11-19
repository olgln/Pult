<!-- The session title in the header. While editing it is a text field holding the title, selected: Enter saves, Esc or leaving the field cancels. A double click on the title starts editing, so the title does not drag the window. -->
<script lang="ts">
  import { MAX_TITLE_CHARS } from "../../lib/sessions/labels/rename.svelte";
  import { focusTerminal } from "../../lib/ui/focus";

  let {
    title,
    editing,
    onstart,
    onsave,
    oncancel,
  }: {
    title: string;
    /** Shows the text field in place of the title. */
    editing: boolean;
    /** A double click on the title. */
    onstart: () => void;
    /** Enter in the field, with what it holds. */
    onsave: (value: string) => void;
    /** Esc in the field, or the field lost the keyboard. */
    oncancel: () => void;
  } = $props();

  /** The field takes the keyboard with the title selected, ready to be typed over. */
  function takeFocus(input: HTMLInputElement): void {
    input.focus();
    input.select();
  }

  function onkeydown(event: KeyboardEvent & { currentTarget: HTMLInputElement }) {
    if (event.isComposing) return;
    if (event.key === "Enter") {
      event.preventDefault();
      onsave(event.currentTarget.value);
    } else if (event.key === "Escape") {
      event.preventDefault();
      oncancel();
    } else {
      return;
    }
    focusTerminal();
  }
</script>

<div class="cell" data-tauri-drag-region="false">
  {#if editing}
    <input
      class="field"
      type="text"
      aria-label="Session title"
      value={title}
      maxlength={MAX_TITLE_CHARS}
      autocomplete="off"
      spellcheck="false"
      {onkeydown}
      onblur={oncancel}
      {@attach takeFocus}
    />
  {:else}
    <!-- The "Rename" button is the keyboard way to the same field. -->
    <!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
    <h1 class="title ellipsis" ondblclick={onstart}>{title}</h1>
  {/if}
</div>

<style>
  .title,
  .field {
    font-size: var(--text-lg);
    font-weight: var(--weight-semibold);
  }

  .field {
    display: block;
    width: 100%;
    min-width: 18em;
    padding: 0 4px;
    border: 1px solid var(--color-cobalt);
    border-radius: var(--radius-tag);
    background: var(--color-panel);
    color: inherit;
    outline: none;
  }
</style>
