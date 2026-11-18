<!-- Right column: the selected session's header and terminal (or why it cannot be shown here), or the empty state. -->
<script lang="ts">
  import EmptyState from "./EmptyState.svelte";
  import Header from "./Header.svelte";
  import Terminal from "./Terminal.svelte";
  import TerminalPlaceholder from "./TerminalPlaceholder.svelte";
  import type { ListState } from "../lib/sessions/list.svelte";
  import type { Session } from "../lib/sessions/session";
  import type { TerminalDeps, TerminalState } from "../lib/terminal/mount";
  import { terminalTarget } from "../lib/terminal/target";

  let {
    session,
    now,
    hasSessions,
    listState = "ready",
    terminalDeps,
  }: {
    session: Session | null;
    now: number;
    hasSessions: boolean;
    listState?: ListState;
    /** Tests replace xterm.js and the backend here. */
    terminalDeps?: (onState: (state: TerminalState) => void) => TerminalDeps;
  } = $props();
</script>

<main class="main">
  {#if session}
    <Header {session} {now} />
    <!-- Step 2: one development session for every session that can be opened here; the
         terminal stays connected while the selection moves between such sessions. -->
    {#if terminalTarget(session)}
      <Terminal deps={terminalDeps} />
    {:else}
      <TerminalPlaceholder {session} />
    {/if}
  {:else}
    <EmptyState {hasSessions} {listState} />
  {/if}
</main>

<style>
  .main {
    display: flex;
    flex-direction: column;
    min-width: 0;
    min-height: 0;
  }
</style>
