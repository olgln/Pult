<!-- Right column: the selected session's header (with its notice, rename, archive and remove) and its pooled terminal (or a note in its place), a new session's terminal, or the empty state. -->
<script lang="ts">
  import EmptyState from "./EmptyState.svelte";
  import Header from "./Header.svelte";
  import PaneNote from "./PaneNote.svelte";
  import TerminalPool from "../terminal/TerminalPool.svelte";
  import type { ListState } from "../../lib/sessions/list/list.svelte";
  import type { TitleRenamer } from "../../lib/sessions/labels/rename.svelte";
  import { NO_PANE, paneNote, type Pane } from "../../lib/sessions/open/pane";
  import type { Session } from "../../lib/sessions/model/session";
  import type { TerminalDeps, TerminalPrefs, TerminalState } from "../../lib/terminal/deps";
  import { EMPTY_POOL, type Pool } from "../../lib/terminal/pool";
  import type { Notice } from "../../lib/ui/notice.svelte";

  let {
    session,
    now,
    hasSessions,
    listState = "ready",
    pane = NO_PANE,
    pool = EMPTY_POOL,
    notice = null,
    renamer,
    onopen,
    onopenineditor,
    onarchive,
    onremove,
    removeArmed = null,
    onended,
    terminalPrefs,
    terminalDeps,
  }: {
    session: Session | null;
    now: number;
    hasSessions: boolean;
    listState?: ListState;
    /** What the pane shows for the selected session. */
    pane?: Pane;
    /** The attached terminals; only `pool.shown` is visible. */
    pool?: Pool;
    /** The header notice; shown only in the header of the session it was made for. */
    notice?: Notice | null;
    /** "Rename" and the title field in the header. */
    renamer: TitleRenamer;
    /** Opens the selected session: "Open session", "Try again", "Reconnect". */
    onopen: () => void;
    /** "Open in VS Code" in the header; disabled without it. */
    onopenineditor?: () => void;
    /** "Archive" / "Unarchive" in the header; disabled without it. */
    onarchive?: () => void;
    /** "Remove" / "Confirm remove" in the header of a background-job session. */
    onremove?: () => void;
    /** The session whose "Remove" waits for the confirming click, if any. */
    removeArmed?: string | null;
    /** A pooled terminal ended or could not open. */
    onended: (key: number) => void;
    /** The terminal settings ("Option key is Meta", renderer). */
    terminalPrefs?: TerminalPrefs;
    /** Tests replace xterm.js and the backend here. */
    terminalDeps?: (onState: (state: TerminalState) => void) => TerminalDeps;
  } = $props();

  const note = $derived(session && paneNote(pane, session));
  const shown = $derived(notice?.id === session?.id ? notice : null);
</script>

<main class="main">
  {#if session}
    <Header
      {session}
      {now}
      notice={shown}
      {renamer}
      {onopenineditor}
      {onarchive}
      {onremove}
      removing={removeArmed === session.id}
    />
    {#if note}
      <PaneNote {note} onaction={onopen} />
    {/if}
  {:else if pane.kind !== "new"}
    <EmptyState {hasSessions} {listState} />
  {/if}
  <TerminalPool {pool} {onended} onreconnect={onopen} prefs={terminalPrefs} deps={terminalDeps} />
</main>

<style>
  .main {
    display: flex;
    flex-direction: column;
    min-width: 0;
    min-height: 0;
  }
</style>
