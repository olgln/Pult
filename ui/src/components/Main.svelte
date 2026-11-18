<!-- Right column: the selected session's header and its pooled terminal (or a note in its place), a new session's terminal, or the empty state. -->
<script lang="ts">
  import EmptyState from "./EmptyState.svelte";
  import Header from "./Header.svelte";
  import Terminal from "./Terminal.svelte";
  import TerminalPlaceholder from "./TerminalPlaceholder.svelte";
  import type { ListState } from "../lib/sessions/list.svelte";
  import { NO_PANE, paneNote, type Pane } from "../lib/sessions/pane";
  import type { Session } from "../lib/sessions/session";
  import type { TerminalDeps, TerminalState } from "../lib/terminal/mount";
  import { EMPTY_POOL, type Pool } from "../lib/terminal/pool";

  let {
    session,
    now,
    hasSessions,
    listState = "ready",
    pane = NO_PANE,
    pool = EMPTY_POOL,
    onopen,
    onended,
    terminalDeps,
  }: {
    session: Session | null;
    now: number;
    hasSessions: boolean;
    listState?: ListState;
    /** What the pane shows for the selected session. */
    pane?: Pane;
    /** The attached terminals; only `pool.shown` is visible. */
    pool?: Pool;
    /** Opens the selected session: "Open session", "Try again", "Reconnect". */
    onopen: () => void;
    /** A pooled terminal ended or could not open. */
    onended: (key: number) => void;
    /** Tests replace xterm.js and the backend here. */
    terminalDeps?: (onState: (state: TerminalState) => void) => TerminalDeps;
  } = $props();

  const note = $derived(session && paneNote(pane, session));
</script>

<main class="main">
  {#if session}
    <Header {session} {now} />
    {#if note}
      <TerminalPlaceholder {note} onaction={onopen} />
    {/if}
  {:else if pane.kind !== "new"}
    <EmptyState {hasSessions} {listState} />
  {/if}
  <!-- Pooled terminals stay mounted (and attached) while hidden, so showing one is instant. -->
  {#each pool.entries as entry (entry.key)}
    <Terminal
      tmuxSession={entry.tmuxSession}
      active={entry.tmuxSession === pool.shown}
      onended={() => onended(entry.key)}
      onreconnect={onopen}
      deps={terminalDeps}
    />
  {/each}
</main>

<style>
  .main {
    display: flex;
    flex-direction: column;
    min-width: 0;
    min-height: 0;
  }
</style>
