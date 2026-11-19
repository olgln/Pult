<!-- Window shell: wires the session workspace (list, opener, "Open in VS Code", "New session" dialog), the clock and the version into the sidebar, the main pane and the dialog. -->
<script lang="ts">
  import { onMount } from "svelte";
  import NewSessionDialog from "./components/dialogs/NewSessionDialog.svelte";
  import SessionPane from "./components/pane/SessionPane.svelte";
  import Sidebar from "./components/sidebar/Sidebar.svelte";
  import { appVersion } from "./lib/backend/app";
  import { Clock } from "./lib/ui/clock.svelte";
  import { Workspace } from "./lib/sessions/workspace.svelte";
  import { loadVersion, type VersionState } from "./lib/ui/version";

  /** Relative times and the waiting glow are recomputed this often. */
  const TICK_MS = 1000;

  const clock = new Clock(TICK_MS);
  let version = $state<VersionState>({ kind: "loading" });
  $effect(() => {
    void loadVersion(appVersion).then((v) => (version = v));
  });

  const workspace = new Workspace();
  const { list, opener, editor } = workspace;

  // One subscription for the window's lifetime (the backend has no unsubscribe yet).
  onMount(() => list.start());
</script>

<div class="shell" inert={workspace.creating}>
  <Sidebar
    sessions={list.sessions}
    now={clock.now}
    selectedId={list.selectedId}
    onselect={(id) => workspace.choose(id)}
    onnew={() => (workspace.creating = true)}
    {version}
    listState={list.state}
    error={list.error}
  />
  <SessionPane
    session={list.selected}
    now={clock.now}
    hasSessions={list.sessions.length > 0}
    listState={list.state}
    pane={opener.pane}
    pool={opener.pool}
    editorNotice={editor.notice}
    onopen={() => opener.open()}
    onopenineditor={() => workspace.openInEditor()}
    onended={(key) => opener.ended(key)}
  />
</div>

{#if workspace.creating}
  <NewSessionDialog
    folders={workspace.folders}
    onstart={(cwd, extra) => workspace.start(cwd, extra)}
    onclose={() => (workspace.creating = false)}
  />
{/if}

<style>
  .shell {
    display: grid;
    grid-template-columns: var(--sidebar-width) minmax(0, 1fr);
    height: 100%;
  }
</style>
