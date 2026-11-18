<!-- A titled block of session rows with a count: the "Needs you" block or one project, optionally with the history limit and its "Show all" button. -->
<script lang="ts">
  import SessionRow from "./SessionRow.svelte";
  import { limitHistory } from "../../lib/sessions/list/history";
  import type { Session } from "../../lib/sessions/model/session";

  let {
    title,
    sessions,
    now,
    selectedId,
    onselect,
    waiting = false,
    limited = false,
  }: {
    title: string;
    sessions: Session[];
    now: number;
    selectedId: string | null;
    onselect: (id: string) => void;
    /** Styles the block as "Needs you" (amber heading). */
    waiting?: boolean;
    /** Shows only the latest sessions that are not running until "Show all" is pressed. */
    limited?: boolean;
  } = $props();

  const id = $props.id();
  let expanded = $state(false);

  const cut = $derived(limitHistory(sessions, selectedId));
  const rows = $derived(limited && !expanded ? cut.shown : sessions);
</script>

<section class="group" class:waiting aria-labelledby={`${id}-head`}>
  <h2 class="head">
    <span id={`${id}-head`}>{title}</span>
    <span class="count numeric">{sessions.length}</span>
  </h2>
  <ul id={`${id}-list`}>
    {#each rows as session (session.id)}
      <li>
        <SessionRow {session} {now} selected={session.id === selectedId} {onselect} />
      </li>
    {/each}
  </ul>
  {#if limited && cut.hidden > 0}
    <button
      type="button"
      class="more"
      aria-expanded={expanded}
      aria-controls={`${id}-list`}
      onclick={() => (expanded = !expanded)}
      >{expanded ? "Show fewer" : `Show all (${sessions.length})`}</button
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
