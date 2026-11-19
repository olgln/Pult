<!-- The pooled terminals of the main pane: all stay mounted (and attached) while hidden, so showing one is instant; only `pool.shown` is visible. -->
<script lang="ts">
  import Terminal from "./Terminal.svelte";
  import type { TerminalDeps, TerminalPrefs, TerminalState } from "../../lib/terminal/deps";
  import type { Pool } from "../../lib/terminal/pool";

  let {
    pool,
    onended,
    onreconnect,
    prefs,
    deps,
  }: {
    pool: Pool;
    /** The terminal `key` ended or could not open. */
    onended: (key: number) => void;
    /** "Reconnect" and "Try again" on any terminal. */
    onreconnect: () => void;
    /** The terminal settings every terminal follows. */
    prefs?: TerminalPrefs;
    /** Tests replace xterm.js and the backend here. */
    deps?: (onState: (state: TerminalState) => void) => TerminalDeps;
  } = $props();
</script>

{#each pool.entries as entry (entry.key)}
  <Terminal
    tmuxSession={entry.tmuxSession}
    active={entry.tmuxSession === pool.shown}
    onended={() => onended(entry.key)}
    {onreconnect}
    {prefs}
    {deps}
  />
{/each}
