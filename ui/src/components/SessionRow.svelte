<!-- One session in the list: lamp, title, tag and time; for a working session, the "doing" line below. -->
<script lang="ts">
  import Lamp from "./Lamp.svelte";
  import { glowLevel } from "../lib/lamp";
  import { placeTag, type Session } from "../lib/session";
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

  const tag = $derived(placeTag(session.place));
  const glow = $derived(glowLevel(session.status, session.since, now));
</script>

<button
  type="button"
  class="row"
  class:selected
  class:waiting={session.status === "needs_you"}
  class:off={session.status === "not_running"}
  aria-current={selected ? "true" : undefined}
  onclick={() => onselect(session.id)}
>
  <span class="lamp-cell"><Lamp status={session.status} {glow} detail={session.error} /></span>
  <span class="name">{session.title}</span>
  <span class="trail">
    {#if tag}<span class="tag">{tag}</span>{/if}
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

  .off .name {
    color: var(--color-muted);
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

  .tag {
    font-size: var(--text-xs);
    color: var(--color-muted);
    border: 1px solid var(--color-line);
    border-radius: var(--radius-tag);
    padding: 0 5px;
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
