<!-- A titled block of session rows with a count: the "Needs you" block or one project. -->
<script lang="ts">
  import SessionRow from "./SessionRow.svelte";
  import type { Session } from "../lib/session";

  let {
    title,
    sessions,
    now,
    selectedId,
    onselect,
    waiting = false,
  }: {
    title: string;
    sessions: Session[];
    now: number;
    selectedId: string | null;
    onselect: (id: string) => void;
    /** Styles the block as "Needs you" (amber heading). */
    waiting?: boolean;
  } = $props();

  const headingId = $props.id();
</script>

<section class="group" class:waiting aria-labelledby={headingId}>
  <h2 class="head">
    <span id={headingId}>{title}</span>
    <span class="count numeric">{sessions.length}</span>
  </h2>
  <ul>
    {#each sessions as session (session.id)}
      <li>
        <SessionRow {session} {now} selected={session.id === selectedId} {onselect} />
      </li>
    {/each}
  </ul>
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
</style>
