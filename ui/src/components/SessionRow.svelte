<!-- One session in the list: lamp, title, tags and time; for a working session, the "doing" line below. -->
<script lang="ts">
  import Lamp from "./Lamp.svelte";
  import SessionTags from "./SessionTags.svelte";
  import { glowLevel } from "../lib/lamp";
  import { runState, waitsForYou, type Session } from "../lib/sessions/session";
  import { relativeTime } from "../lib/time";

  let {
    session,
    now,
    selected,
    onselect,
  }: {
    session: Session;
    now: number;
    selected: boolean;
    onselect: (id: string) => void;
  } = $props();

  const run = $derived(runState(session));
  const glow = $derived(glowLevel(session.status, session.since, now));
</script>

<button
  type="button"
  class="row"
  class:selected
  class:waiting={waitsForYou(session)}
  class:off={run === "stopped"}
  class:unknown={run === "unknown"}
  aria-current={selected ? "true" : undefined}
  onclick={() => onselect(session.id)}
>
  <span class="lamp-cell">
    <Lamp status={session.status} {glow} detail={session.error} unknown={run === "unknown"} />
  </span>
  <span class="name">{session.title}</span>
  <span class="trail">
    <SessionTags {session} />
    <time class="time numeric" datetime={new Date(session.since).toISOString()}
      >{relativeTime(session.since, now)}</time
    >
  </span>
  {#if session.doing}
    <span class="doing"><b>{`${session.doing.tool}:`}</b>{` ${session.doing.detail}`}</span>
  {/if}
</button>

<style>
  .row {
    display: grid;
    grid-template-columns: var(--lamp-column) 1fr auto;
    column-gap: var(--space-2);
    align-items: center;
    width: 100%;
    padding: 6px var(--space-2);
    border-radius: var(--radius-row);
  }

  .row:hover {
    background: var(--color-hover);
  }

  .row.selected {
    background: var(--color-panel);
    box-shadow: inset 2px 0 0 var(--color-cobalt);
  }

  .lamp-cell {
    display: flex;
    justify-content: center;
  }

  .name {
    min-width: 0;
    font-weight: var(--weight-medium);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .off .name,
  .unknown .name {
    color: var(--color-muted);
  }

  .unknown .name {
    font-style: italic;
  }

  .trail {
    display: flex;
    align-items: center;
    gap: 6px;
  }

  .time {
    font-size: var(--text-sm);
    color: var(--color-muted);
  }

  .waiting .time {
    color: var(--color-amber);
  }

  .doing {
    grid-column: 2 / 4;
    font-size: var(--text-sm);
    color: var(--color-muted);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .doing b {
    color: var(--color-doing-tool);
    font-weight: var(--weight-medium);
  }
</style>
