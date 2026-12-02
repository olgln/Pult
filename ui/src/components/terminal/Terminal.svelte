<!-- A live terminal of the main pane (xterm.js on a tmux client), with a note while connecting, after a failure or a detach; hidden while pooled. -->
<script lang="ts">
  import "@xterm/xterm/css/xterm.css";
  import { untrack } from "svelte";
  import { DEFAULT_PREFS } from "../../lib/backend/prefs";
  import { defaultDeps } from "../../lib/terminal/defaults";
  import type { TerminalDeps, TerminalPrefs, TerminalState } from "../../lib/terminal/deps";
  import { mountTerminal, type MountedTerminal } from "../../lib/terminal/mount";
  import { statusNote } from "../../lib/terminal/status";

  let {
    tmuxSession,
    active = true,
    onended,
    onreconnect,
    prefs = DEFAULT_PREFS,
    deps = defaultDeps,
  }: {
    /** The tmux session to attach to; fixed for the life of the component. */
    tmuxSession: string;
    /** Shown in the pane; a hidden terminal stays attached (`display: none`). */
    active?: boolean;
    /** The stream ended (detached, session exited) or the terminal could not open. */
    onended?: () => void;
    /** "Reconnect" and "Try again" call this when given; otherwise the terminal reattaches. */
    onreconnect?: () => void;
    /** Option as Meta applies at once; the renderer when the terminal (re)connects. */
    prefs?: TerminalPrefs;
    /** Tests replace xterm.js and the backend here. */
    deps?: (onState: (state: TerminalState) => void) => TerminalDeps;
  } = $props();

  let status = $state<TerminalState>({ kind: "connecting" });
  let attempt = $state(0);
  const note = $derived(statusNote(status));
  let mounted: MountedTerminal | null = null;

  function onState(next: TerminalState) {
    status = next;
    if (next.kind === "detached" || next.kind === "failed") onended?.();
  }

  /** Mounts the terminal; runs again only on `attempt` (the key block), never because a
   *  parent re-rendered: that would detach and re-attach the tmux client. */
  function connect(host: HTMLElement) {
    status = { kind: "connecting" };
    const make = untrack(() => deps);
    const target = untrack(() => tmuxSession);
    const terminal = mountTerminal(host, target, make(onState), () => prefs);
    mounted = terminal;
    return () => terminal.dispose();
  }

  // Shown again after being hidden: fit the size it may have missed and take the keyboard.
  $effect(() => {
    if (active) untrack(() => mounted?.show());
  });

  // The "Option key is Meta" setting reaches the open terminal too.
  $effect(() => {
    const on = prefs.optionIsMeta;
    untrack(() => mounted?.setOptionIsMeta(on));
  });

  function reconnect() {
    if (onreconnect) onreconnect();
    else attempt += 1;
  }
</script>

<section
  class="screen"
  aria-label="Terminal"
  data-state={status.kind}
  data-tmux-session={tmuxSession}
  data-terminal-shown={active ? "" : undefined}
  style:display={active ? undefined : "none"}
>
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
