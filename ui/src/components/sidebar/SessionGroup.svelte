<!-- A titled block of session rows with a count: the "Needs you" block or one project, optionally with the "Show all" button of the history limit. -->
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
    limitHides = 0,
    expanded = false,
    ontoggle,
    hints = false,
    ambiguous = new Set(),
    onarchive,
  }: {
    title: string;
    /** The rows on screen, in order. */
    rows: Session[];
    /** How many sessions the group has; more than `rows` while the history limit applies. */
    count: number;
    /** The position of the first row in the sidebar's order, for the ⌘-digits. */
    start?: number;
    now: number;
    selectedId: string | null;
    onselect: (id: string) => void;
    /** Styles the block as "Needs you" (amber heading). */
    waiting?: boolean;
    /** How many rows the history limit hides while collapsed; above 0 shows "Show all". */
    limitHides?: number;
    /** "Show all" is pressed. */
    expanded?: boolean;
    /** "Show all" / "Show fewer". */
    ontoggle?: () => void;
    /** Shows the rows' ⌘-digits (while ⌘ is held). */
    hints?: boolean;
    /** The ids of same-titled sessions; their rows show the detail line. */
    ambiguous?: ReadonlySet<string>;
    /** A row's "Archive" / "Unarchive"; the rows have no such button without it. */
    onarchive?: (id: string) => void;
  } = $props();

  const id = $props.id();
</script>

<section class="group" class:waiting aria-labelledby={`${id}-head`}>
  <h2 class="head">
    <span id={`${id}-head`}>{title}</span>
    <span class="count numeric">{count}</span>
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
  {#if limitHides > 0}
    <button
      type="button"
      class="more"
      aria-expanded={expanded}
      aria-controls={`${id}-list`}
      onclick={() => ontoggle?.()}>{expanded ? "Show fewer" : `Show all (${count})`}</button
    >
  {/if}
</section>

<style>
  .group {
    margin-top: 14px;
  }

  .head {
    display: flex;
    justify-content: space-between;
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
