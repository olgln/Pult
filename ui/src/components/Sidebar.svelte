<!-- Left column: title strip (drag region, room for the window buttons), search, the grouped session list, "New session". -->
<script lang="ts">
  import NewSession from "./NewSession.svelte";
  import SearchField from "./SearchField.svelte";
  import SessionGroup from "./SessionGroup.svelte";
  import { sidebarSections } from "../lib/grouping";
  import { filterSessions } from "../lib/search";
  import type { Session } from "../lib/session";
  import { versionLabel, type VersionState } from "../lib/version";

  let {
    sessions,
    now,
    selectedId,
    onselect,
    onnew,
    version,
  }: {
    sessions: Session[];
    now: number;
    selectedId: string | null;
    onselect: (id: string) => void;
    onnew?: () => void;
    version: VersionState;
  } = $props();

  let query = $state("");

  const sections = $derived(sidebarSections(filterSessions(sessions, query)));
  const empty = $derived(sections.needsYou.length === 0 && sections.projects.length === 0);
</script>

<aside class="sidebar" aria-label="Sessions">
  <div class="titlebar" data-tauri-drag-region="deep">
    <span class="version" data-testid="version">{versionLabel(version)}</span>
  </div>

  <SearchField bind:query />

  <nav class="list" aria-label="Session list">
    {#if sections.needsYou.length > 0}
      <SessionGroup
        title="Needs you"
        waiting
        sessions={sections.needsYou}
        {now}
        {selectedId}
        {onselect}
      />
    {/if}
    {#each sections.projects as group (group.project)}
      <SessionGroup title={group.project} sessions={group.sessions} {now} {selectedId} {onselect} />
    {/each}
    {#if empty}
      <p class="empty">
        {sessions.length === 0 ? "No sessions yet." : "No sessions match the search."}
      </p>
    {/if}
  </nav>

  <NewSession {onnew} />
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
</style>
