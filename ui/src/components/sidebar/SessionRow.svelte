<!-- One session in the list: lamp, title, tags and time; for a working session, the "doing" line and the subagent count below. -->
<script lang="ts">
  import Lamp from "../shared/Lamp.svelte";
  import SessionTags from "../shared/SessionTags.svelte";
  import { glowLevel } from "../../lib/sessions/model/lamp";
  import { runState, waitsForYou, type Session } from "../../lib/sessions/model/session";
  import { subagentsText } from "../../lib/sessions/model/subagents";
  import { relativeTime } from "../../lib/ui/time";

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
  const subagents = $derived(subagentsText(session.subagents));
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
  <span class="name ellipsis">{session.title}</span>
  <span class="trail">
    <SessionTags {session} />
    <time class="time numeric" datetime={new Date(session.since).toISOString()}
      >{relativeTime(session.since, now)}</time
    >
  </span>
  {#if session.doing}
    <span class="doing ellipsis"><b>{`${session.doing.tool}:`}</b>{` ${session.doing.detail}`}</span>
  {/if}
  {#if subagents}
    <span class="subagents ellipsis">{subagents}</span>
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
    box-shadow: var(--selected-edge);
  }

  .lamp-cell {
    display: flex;
    justify-content: center;
  }

  .name {
    min-width: 0;
    font-weight: var(--weight-medium);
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

  .doing,
  .subagents {
    grid-column: 2 / 4;
    font-size: var(--text-sm);
    color: var(--color-muted);
  }

  .doing b {
    color: var(--color-doing-tool);
    font-weight: var(--weight-medium);
  }
</style>
