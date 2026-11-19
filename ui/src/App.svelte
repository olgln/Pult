<!-- Window shell: wires the session workspace (list, opener, header actions and notice, preferences, "New session" and settings dialogs), the window shortcuts, the clock and the version into the sidebar, the main pane and the dialogs. -->
<script lang="ts">
  import { onMount } from "svelte";
  import NewSessionDialog from "./components/dialogs/NewSessionDialog.svelte";
  import SettingsDialog from "./components/dialogs/SettingsDialog.svelte";
  import SessionPane from "./components/pane/SessionPane.svelte";
  import Sidebar from "./components/sidebar/Sidebar.svelte";
  import { appVersion } from "./lib/backend/app";
  import { Clock } from "./lib/ui/clock.svelte";
  import { ShortcutHints } from "./lib/ui/hints.svelte";
  import { appShortcut } from "./lib/ui/shortcuts";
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
  const { list, opener, prefs } = workspace;
  const hints = new ShortcutHints();
  let sidebar: Sidebar;

  // One subscription for the window's lifetime (the backend has no unsubscribe yet), and
  // the preferences, loaded once.
  onMount(() => workspace.connect());

  /**
   * Every window shortcut, also while the terminal has the keyboard (xterm.js leaves ⌘ keys
   * to the app, see `lib/terminal/keys.ts`). An open dialog and the title field keep their
   * keys to themselves.
   */
  function onkeydown(event: KeyboardEvent) {
    const shortcut = appShortcut(event);
    if (shortcut === null || workspace.shortcutsPaused) return;
    event.preventDefault();
    if (shortcut.kind === "search") sidebar.focusSearch();
    else workspace.shortcut(shortcut);
  }
</script>

<svelte:window {onkeydown} />

<div class="shell" inert={workspace.dialogOpen}>
  <Sidebar
    bind:this={sidebar}
    view={workspace.view}
    now={clock.now}
    hints={hints.shown && !workspace.shortcutsPaused}
    onselect={(id) => workspace.choose(id)}
    onarchive={(id) => void workspace.toggleArchiveOf(id)}
    onnew={() => (workspace.creating = true)}
    onsettings={() => workspace.openSettings()}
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
    notice={workspace.notice.shown}
    renamer={workspace.renamer}
    onopen={() => opener.open()}
    onopenineditor={() => workspace.openInEditor()}
    onarchive={() => void workspace.toggleArchive()}
    onremove={() => void workspace.remover.click(list.selected)}
    removeArmed={workspace.remover.armed}
    onended={(key) => opener.ended(key)}
    terminalPrefs={prefs.current}
  />
</div>

{#if workspace.creating}
  <NewSessionDialog
    folders={workspace.folders}
    onstart={(cwd, extra) => workspace.start(cwd, extra)}
    onclose={() => (workspace.creating = false)}
  />
{/if}

{#if workspace.settings}
  <SettingsDialog
    initial={prefs.current}
    error={prefs.error}
    onsave={(next) => prefs.save(next)}
    onclose={() => (workspace.settings = false)}
  />
{/if}

<style>
  .shell {
    display: grid;
    grid-template-columns: var(--sidebar-width) minmax(0, 1fr);
    height: 100%;
  }
</style>
