<!-- Right column: the selected session's header and its pooled terminal (or a note in its place), a new session's terminal, or the empty state. -->
<script lang="ts">
  import EmptyState from "./EmptyState.svelte";
  import Header from "./Header.svelte";
  import PaneNote from "./PaneNote.svelte";
  import TerminalPool from "../terminal/TerminalPool.svelte";
  import type { ListState } from "../../lib/sessions/list/list.svelte";
  import { NO_PANE, paneNote, type Pane } from "../../lib/sessions/open/pane";
  import type { Session } from "../../lib/sessions/model/session";
  import type { TerminalDeps, TerminalState } from "../../lib/terminal/deps";
  import { EMPTY_POOL, type Pool } from "../../lib/terminal/pool";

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
      <PaneNote {note} onaction={onopen} />
    {/if}
  {:else if pane.kind !== "new"}
    <EmptyState {hasSessions} {listState} />
  {/if}
  <TerminalPool {pool} {onended} onreconnect={onopen} deps={terminalDeps} />
</main>

<style>
  .main {
    display: flex;
    flex-direction: column;
    min-width: 0;
    min-height: 0;
  }
</style>
