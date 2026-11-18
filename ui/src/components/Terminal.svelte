<!-- The live terminal of the main pane (xterm.js on a tmux client), with a note while connecting, after a failure or a detach. -->
<script lang="ts">
  import "@xterm/xterm/css/xterm.css";
  import { untrack } from "svelte";
  import { defaultDeps } from "../lib/terminal/defaults";
  import { mountTerminal, type TerminalDeps, type TerminalState } from "../lib/terminal/mount";
  import { statusNote } from "../lib/terminal/status";

  let {
    deps = defaultDeps,
  }: {
    /** Tests replace xterm.js and the backend here. */
    deps?: (onState: (state: TerminalState) => void) => TerminalDeps;
  } = $props();

  let status = $state<TerminalState>({ kind: "connecting" });
  let attempt = $state(0);
  const note = $derived(statusNote(status));

  /** Mounts the terminal; runs again only on `attempt` (the key block), never because a
   *  parent re-rendered: that would detach and re-attach the tmux client. */
  function connect(host: HTMLElement) {
    status = { kind: "connecting" };
    const make = untrack(() => deps);
    return mountTerminal(
      host,
      make((next) => (status = next)),
    );
  }

  function reconnect() {
    attempt += 1;
  }
</script>

<section class="screen" aria-label="Terminal" data-state={status.kind}>
  {#key attempt}
    <div class="host" {@attach connect}></div>
  {/key}
  {#if note}
    <div class="note" role={note.role}>
      <p>{note.text}</p>
      {#if note.action}
        <button type="button" onclick={reconnect}>{note.action}</button>
      {/if}
    </div>
  {/if}
</section>

<style>
  .screen {
    position: relative;
    flex: 1;
    min-height: 0;
    display: flex;
    padding: var(--space-3);
    background: var(--color-screen);
  }

  /* No padding here: the fit addon measures this box. */
  .host {
    flex: 1;
    min-width: 0;
    min-height: 0;
    overflow: hidden;
  }

  .note {
    position: absolute;
    inset: auto var(--space-3) var(--space-3);
    display: flex;
    align-items: center;
    gap: var(--space-3);
    padding: var(--space-2) var(--space-3);
    border-radius: var(--radius-card);
    background: var(--color-panel);
    color: var(--color-muted);
    font-size: var(--text-sm);
  }

  .note button {
    padding: 3px 10px;
    border-radius: var(--radius-button);
    background: var(--color-graphite);
    color: var(--color-text);
  }
</style>
