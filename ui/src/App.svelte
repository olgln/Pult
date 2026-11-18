<!-- Window shell: holds the live session list, the selection and the clock, and lays out sidebar and main pane. -->
<script lang="ts">
  import { onMount } from "svelte";
  import Main from "./components/Main.svelte";
  import Sidebar from "./components/Sidebar.svelte";
  import { appVersion } from "./lib/api";
  import { SessionList } from "./lib/sessions/list.svelte";
  import type { VersionState } from "./lib/version";

  /** Relative times and the waiting glow are recomputed this often. */
  const TICK_MS = 1000;

  // The list opens on the session that has waited longest, once the first list arrives.
  const list = new SessionList();

  let now = $state(Date.now());
  let version = $state<VersionState>({ kind: "loading" });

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

  // One subscription for the window's lifetime (the backend has no unsubscribe yet).
  onMount(() => list.start());
</script>

<div class="shell">
  <Sidebar
    sessions={list.sessions}
    {now}
    selectedId={list.selectedId}
    onselect={(id) => list.select(id)}
    {version}
    listState={list.state}
    error={list.error}
  />
  <Main
    session={list.selected}
    {now}
    hasSessions={list.sessions.length > 0}
    listState={list.state}
  />
</div>

<style>
  .shell {
    display: grid;
    grid-template-columns: var(--sidebar-width) minmax(0, 1fr);
    height: 100%;
  }
</style>
