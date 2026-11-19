<!-- Left column: title strip (drag region, room for the window buttons), search, the grouped session list as the view shows it (or why there is none yet), each project a folder that folds by its heading, with its "History" button, the archive toggle below it, "New session", and a quiet "Settings". -->
<script lang="ts">
  import NewSessionButton from "./NewSessionButton.svelte";
  import SearchField from "./SearchField.svelte";
  import SessionGroup from "./SessionGroup.svelte";
  import SettingsButton from "./SettingsButton.svelte";
  import type { ListState } from "../../lib/sessions/list/list.svelte";
  import type { ListView } from "../../lib/sessions/list/view.svelte";
  import { versionLabel, type VersionState } from "../../lib/ui/version";

  let {
    view,
    now,
    onselect,
    onarchive,
    onnew,
    onsettings,
    version,
    listState = "ready",
    error = null,
    hints = false,
  }: {
    /** The search, the projects whose history is shown, the folded folders and the rows in the order ⌘1 … ⌘9 follow. */
    view: ListView;
    now: number;
    onselect: (id: string) => void;
    /** A row's "Archive" / "Unarchive", without selecting it; the rows have no such button without it. */
    onarchive?: (id: string) => void;
    onnew?: () => void;
    /** Opens the settings dialog; no "Settings" button without it. */
    onsettings?: () => void;
    version: VersionState;
    listState?: ListState;
    /** Why the list is unavailable, for the tooltip. */
    error?: string | null;
    /** Shows the ⌘-digits of the first nine rows (while ⌘ is held). */
    hints?: boolean;
  } = $props();

  let search: SearchField;

  /** ⌘K. */
  export function focusSearch(): void {
    search.focus();
  }

  const sections = $derived(view.visible);
</script>

<aside class="sidebar" aria-label="Sessions">
  <div class="titlebar" data-tauri-drag-region="deep">
    <span class="version" data-testid="version">{versionLabel(version)}</span>
  </div>

  <SearchField bind:this={search} bind:query={view.query} />

  <nav class="list" aria-label="Session list">
    {#if listState === "loading"}
      <p class="empty" role="status">Loading sessions…</p>
    {:else if listState === "unavailable"}
      <p class="empty" role="status" title={error ?? undefined}>Session list unavailable.</p>
    {:else}
      {#if sections.needsYou.length > 0}
        <SessionGroup
          title="Needs you"
          waiting
          rows={sections.needsYou}
          count={sections.needsYou.length}
          {now}
          selectedId={view.selectedId}
          {onselect}
          {onarchive}
          ambiguous={view.ambiguous}
          {hints}
        />
      {/if}
      {#each sections.projects as group (group.project)}
        <SessionGroup
          title={group.project}
          rows={group.rows}
          count={group.count}
          start={group.start}
          history={group.history}
          expanded={group.expanded}
          ontoggle={() => view.toggle(group.project)}
          collapsible
          collapsed={group.collapsed}
          oncollapse={() => view.toggleCollapsed(group.project)}
          {now}
          selectedId={view.selectedId}
          {onselect}
          {onarchive}
          ambiguous={view.ambiguous}
          {hints}
        />
      {/each}
      {#if view.emptyNote}
        <p class="empty">{view.emptyNote}</p>
      {/if}
      {#if view.archiveToggle}
        <div class="toggles">
          <button
            type="button"
            class="toggle"
            onclick={() => view.toggleArchived()}>{view.archiveToggle}</button
          >
        </div>
      {/if}
    {/if}
  </nav>

  <NewSessionButton {onnew} />
  {#if onsettings}
    <SettingsButton {onsettings} />
  {/if}
</aside>

<style>
  .sidebar {
    display: flex;
    flex-direction: column;
    min-height: 0;
    background: var(--color-graphite);
    border-right: 1px solid var(--color-line);
  }

  .titlebar {
    flex: none;
    display: flex;
    align-items: center;
    justify-content: flex-end;
    height: var(--bar-height);
    padding: 0 var(--space-4) 0 var(--traffic-lights-width);
  }

  .version {
    font-size: var(--text-sm);
    color: var(--color-muted);
  }

  .list {
    flex: 1;
    min-height: 0;
    overflow: auto;
    padding: var(--space-1) var(--space-2) var(--space-2);
  }

  .empty {
    padding: 14px var(--space-2) 0;
    color: var(--color-muted);
  }

  .toggles {
    display: flex;
    flex-wrap: wrap;
    gap: var(--space-1);
    margin-top: 14px;
  }

  .toggle {
    padding: 3px var(--space-2);
    border-radius: var(--radius-row);
    font-size: var(--text-sm);
    color: var(--color-muted);
  }

  .toggle:hover {
    background: var(--color-hover);
    color: inherit;
  }
</style>
