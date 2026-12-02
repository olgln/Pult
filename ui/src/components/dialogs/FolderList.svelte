<!-- The "Folder" field of the "New session" dialog: the folders as a single-select listbox (arrows, Home, End; Enter submits), or a note when there are none. -->
<script lang="ts">
  import { moveIndex } from "../../lib/ui/listbox";
  import { shortPath, type Folder } from "../../lib/sessions/new/folders";

  let {
    folders,
    index,
    onchoose,
    onsubmit,
  }: {
    folders: Folder[];
    /** The chosen folder's index in `folders`, or -1. */
    index: number;
    onchoose: (cwd: string) => void;
    /** Enter in the list. */
    onsubmit: () => void;
  } = $props();

  const uid = $props.id();
  const optionId = (i: number) => `${uid}-f${i}`;

  /** A click on an option chooses it (the list itself takes focus). */
  function onclick(event: MouseEvent) {
    const option = (event.target as Element).closest<HTMLElement>("[data-cwd]");
    if (option) onchoose(option.dataset.cwd!);
  }

  function onkeydown(event: KeyboardEvent) {
    if (event.key === "Enter") {
      event.preventDefault();
      onsubmit();
      return;
    }
    const next = moveIndex(index >= 0 ? index : null, folders.length, event.key);
    if (next === null) return;
    event.preventDefault();
    onchoose(folders[next]!.cwd);
  }
</script>

<span class="field-label" id="{uid}-label">Folder</span>
{#if folders.length > 0}
  <ul
    class="folders"
    role="listbox"
    tabindex="0"
    aria-labelledby="{uid}-label"
    aria-activedescendant={index >= 0 ? optionId(index) : undefined}
    {onkeydown}
    {onclick}
  >
    {#each folders as item, i (item.cwd)}
      <li
        id={optionId(i)}
        role="option"
        aria-selected={i === index}
        class:selected={i === index}
        title={item.cwd}
        data-cwd={item.cwd}
      >
        <span class="project ellipsis">{item.project}</span>
        <span class="path ellipsis">{shortPath(item.cwd)}</span>
      </li>
    {/each}
  </ul>
{:else}
  <p class="none">No recent folders.</p>
{/if}

<style>
  /* At most nine rows (eight recent and a picked folder): no scrolling needed. */
  .folders {
    padding: 2px;
    border-radius: var(--radius-row);
  }

  .folders li {
    display: flex;
    align-items: baseline;
    gap: var(--space-2);
    padding: 6px var(--space-2);
    border-radius: var(--radius-row);
  }

  .folders li:hover {
    background: var(--color-hover);
  }

  .folders li.selected {
    background: var(--color-panel);
    box-shadow: var(--selected-edge);
  }

  .project {
    flex: none;
    max-width: 50%;
    font-weight: var(--weight-medium);
  }

  .path {
    min-width: 0;
    font-size: var(--text-sm);
    color: var(--color-muted);
  }

  .none {
    padding: 6px 0;
    color: var(--color-muted);
  }
</style>
