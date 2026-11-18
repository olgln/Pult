<!-- Right column: the selected session's header and terminal, or the empty state. -->
<script lang="ts">
  import EmptyState from "./EmptyState.svelte";
  import Header from "./Header.svelte";
  import TerminalPlaceholder from "./TerminalPlaceholder.svelte";
  import type { Session } from "../lib/session";

  let {
    session,
    now,
    hasSessions,
  }: {
    session: Session | null;
    now: number;
    hasSessions: boolean;
  } = $props();
</script>

<main class="main">
  {#if session}
    <Header {session} {now} />
    <TerminalPlaceholder {session} />
  {:else}
    <EmptyState {hasSessions} />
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
