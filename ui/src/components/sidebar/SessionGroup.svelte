<!-- A titled block of session rows with a count: the "Needs you" block, or one project as a folder that folds by its heading, optionally with the project's "History" button. -->
<script lang="ts">
  import SessionRow from "./SessionRow.svelte";
  import { rowDigit } from "../../lib/sessions/list/visible";
  import type { Session } from "../../lib/sessions/model/session";

  let {
    title,
    rows,
    count,
    start = 0,
    now,
    selectedId,
    onselect,
    waiting = false,
    history = 0,
    expanded = false,
    ontoggle,
    collapsible = false,
    collapsed = false,
    oncollapse,
    hints = false,
    ambiguous = new Set(),
    onarchive,
  }: {
    title: string;
    /** The rows on screen, in order. */
    rows: Session[];
    /** The heading's count: every row of "Needs you", a project's current sessions; not shown when 0. */
    count: number;
    /** The position of the first row in the sidebar's order, for the ⌘-digits. */
    start?: number;
    now: number;
    selectedId: string | null;
    onselect: (id: string) => void;
    /** Styles the block as "Needs you" (amber heading). */
    waiting?: boolean;
    /** How many history sessions the "History" button reveals; above 0 shows the button. */
    history?: number;
    /** The "History" button is pressed: the history rows are shown. */
    expanded?: boolean;
    /** "History (N)" / "Hide history". */
    ontoggle?: () => void;
    /** A project folder: the heading is a disclosure button and the rows are indented under it. */
    collapsible?: boolean;
    /** The folder is folded (the rows given are what still shows: the selected one, if any). */
    collapsed?: boolean;
    /** The heading's button: folds or opens the folder. */
    oncollapse?: () => void;
    /** Shows the rows' ⌘-digits (while ⌘ is held). */
    hints?: boolean;
    /** The ids of same-titled sessions; their rows show the detail line. */
    ambiguous?: ReadonlySet<string>;
    /** A row's "Archive" / "Unarchive"; the rows have no such button without it. */
    onarchive?: (id: string) => void;
  } = $props();

  const id = $props.id();
</script>

{#snippet label()}
  <span id={`${id}-head`}>{title}</span>
  {#if count > 0}
    <span class="count numeric">({count})</span>
  {/if}
{/snippet}

<section class="group" class:waiting class:folder={collapsible} aria-labelledby={`${id}-head`}>
  <h2 class="head">
    {#if collapsible}
      <button
        type="button"
        class="fold"
        aria-expanded={!collapsed}
        aria-controls={`${id}-list`}
        onclick={() => oncollapse?.()}
      >
        <svg class="icon chevron" viewBox="0 0 14 14" aria-hidden="true">
          <path d="M5.5 3.5 9 7l-3.5 3.5" />
        </svg>
        <svg class="icon" viewBox="0 0 14 14" aria-hidden="true">
          <path d="M1.75 3.75c0-.55.45-1 1-1h2.6l1.4 1.5h4.5c.55 0 1 .45 1 1v5c0 .55-.45 1-1 1h-8.5c-.55 0-1-.45-1-1z" />
        </svg>
        {@render label()}
      </button>
    {:else}
      {@render label()}
    {/if}
  </h2>
  <ul id={`${id}-list`}>
    {#each rows as session, i (session.id)}
      <li>
        <SessionRow
          {session}
          {now}
          selected={session.id === selectedId}
          {onselect}
          digit={rowDigit(start + i)}
          hint={hints}
          ambiguous={ambiguous.has(session.id)}
          {onarchive}
        />
      </li>
    {/each}
  </ul>
  {#if history > 0 && !collapsed}
    <button
      type="button"
      class="more"
      aria-expanded={expanded}
      aria-controls={`${id}-list`}
      onclick={() => ontoggle?.()}>{expanded ? "Hide history" : `History (${history})`}</button
    >
  {/if}
</section>

<style>
  .group {
    margin-top: 14px;
  }

  .head {
    display: flex;
    gap: var(--space-1);
    align-items: baseline;
    padding: 0 var(--space-2) var(--space-1);
    font-size: var(--text-sm);
    font-weight: var(--weight-semibold);
    color: var(--color-muted);
  }

  .waiting .head {
    color: var(--color-amber);
  }

  .count {
    font-weight: var(--weight-medium);
  }

  /* A folder's heading: chevron, folder icon, name and count, as quiet as a plain heading. */
  .folder .head {
    padding: 0 0 2px;
  }

  .fold {
    display: flex;
    gap: var(--space-1);
    align-items: center;
    width: 100%;
    padding: 2px var(--space-2);
    border-radius: var(--radius-row);
  }

  .fold:hover {
    color: var(--color-text);
  }

  .icon {
    flex: none;
    width: var(--icon-size);
    height: var(--icon-size);
    fill: none;
    stroke: currentColor;
    stroke-width: 1.3;
    stroke-linecap: round;
    stroke-linejoin: round;
  }

  .chevron {
    transition: transform var(--fold-duration) ease-out;
  }

  .fold[aria-expanded="true"] .chevron {
    transform: rotate(90deg);
  }

  /* The rows and the History button sit under the folder icon, like a tree. */
  .folder ul,
  .folder .more {
    margin-left: calc(var(--icon-size) + var(--space-1));
  }

  @media (prefers-reduced-motion: reduce) {
    .chevron {
      transition: none;
    }
  }

  .more {
    margin-top: 2px;
    padding: 3px var(--space-2);
    border-radius: var(--radius-row);
    font-size: var(--text-sm);
    color: var(--color-muted);
  }

  .more:hover {
    background: var(--color-hover);
    color: inherit;
  }
</style>
