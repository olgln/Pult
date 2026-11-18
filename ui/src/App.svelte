<!-- Window shell: holds the session list, the selection and the clock, and lays out sidebar and main pane. -->
<script lang="ts">
  import Main from "./components/Main.svelte";
  import Sidebar from "./components/Sidebar.svelte";
  import { appVersion } from "./lib/api";
  import { longestWaiting } from "./lib/grouping";
  import { sampleSessions } from "./lib/sample";
  import type { Session } from "./lib/session";
  import type { VersionState } from "./lib/version";

  /** Relative times and the waiting glow are recomputed this often. */
  const TICK_MS = 1000;

  let {
    // Placeholder data until the session list comes from pult-core.
    sessions = sampleSessions(Date.now()),
  }: { sessions?: Session[] } = $props();

  let now = $state(Date.now());
  let version = $state<VersionState>({ kind: "loading" });
  // The window opens on the session that has waited longest, if any.
  // svelte-ignore state_referenced_locally
  let selectedId = $state<string | null>(longestWaiting(sessions)?.id ?? null);

  const selected = $derived(sessions.find((s) => s.id === selectedId) ?? null);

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
</script>

<div class="shell">
  <Sidebar {sessions} {now} {selectedId} onselect={(id) => (selectedId = id)} {version} />
  <Main session={selected} {now} hasSessions={sessions.length > 0} />
</div>

<style>
  .shell {
    display: grid;
    grid-template-columns: var(--sidebar-width) minmax(0, 1fr);
    height: 100%;
  }
</style>
