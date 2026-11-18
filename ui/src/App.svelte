<!-- Window shell: holds the live session list, the selection, the opened sessions, the "New session" dialog and the clock, and lays out sidebar and main pane. -->
<script lang="ts">
  import { onMount, untrack } from "svelte";
  import Main from "./components/Main.svelte";
  import NewSessionDialog from "./components/NewSessionDialog.svelte";
  import Sidebar from "./components/Sidebar.svelte";
  import { appVersion } from "./lib/api";
  import { SessionList } from "./lib/sessions/list.svelte";
  import { newSession, recentFolders } from "./lib/sessions/new";
  import { SessionOpener } from "./lib/sessions/opener.svelte";
  import type { VersionState } from "./lib/version";

  /** Relative times and the waiting glow are recomputed this often. */
  const TICK_MS = 1000;

  // The list opens on the session that has waited longest, once the first list arrives.
  const list = new SessionList();
  // Opens the selected session once per selection; automatic selections open only what runs in tmux.
  const opener = new SessionOpener();

  let now = $state(Date.now());
  let version = $state<VersionState>({ kind: "loading" });
  let creating = $state(false);

  $effect(() => {
    const timer = setInterval(() => (now = Date.now()), TICK_MS);
    return () => clearInterval(timer);
  });

  $effect(() => {
    appVersion().then(
      (v) => (version = { kind: "ready", version: v }),
      () => (version = { kind: "failed" }),
    );
  });

  /** A click or Enter on a row: always opens it. */
  function choose(id: string) {
    list.select(id);
    opener.select(list.selected, true);
  }

  // Automatic selections (the first list, a fallback) and list refreshes of the selected row.
  $effect(() => {
    const selected = list.selected;
    untrack(() => opener.select(selected, false));
  });

  /**
   * Start in the "New session" dialog. On attach the dialog closes and the new terminal is
   * shown with nothing selected; otherwise the dialog shows the backend's answer.
   */
  async function start(cwd: string, extra: string[]): Promise<string | null> {
    const opened = await newSession(cwd, extra);
    if (opened.result !== "attach") return opened.message;
    creating = false;
    list.deselect();
    opener.showNew(opened.tmuxSession);
    return null;
  }

  // The new session's row is selected once it appears in the list, running in its tmux session.
  $effect(() => {
    const id = opener.newRow(list.sessions);
    if (id !== null) untrack(() => list.select(id));
  });

  // One subscription for the window's lifetime (the backend has no unsubscribe yet).
  onMount(() => list.start());
</script>

<div class="shell" inert={creating}>
  <Sidebar
    sessions={list.sessions}
    {now}
    selectedId={list.selectedId}
    onselect={choose}
    onnew={() => (creating = true)}
    {version}
    listState={list.state}
    error={list.error}
  />
  <Main
    session={list.selected}
    {now}
    hasSessions={list.sessions.length > 0}
    listState={list.state}
    pane={opener.pane}
    pool={opener.pool}
    onopen={() => opener.open()}
    onended={(key) => opener.ended(key)}
  />
</div>

{#if creating}
  <NewSessionDialog
    folders={recentFolders(list.sessions)}
    onstart={start}
    onclose={() => (creating = false)}
  />
{/if}

<style>
  .shell {
    display: grid;
    grid-template-columns: var(--sidebar-width) minmax(0, 1fr);
    height: 100%;
  }
</style>
