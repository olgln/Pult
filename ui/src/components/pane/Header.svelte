<!-- Session header above the terminal: the title (editable in place), state in words (error text in its tooltip), working subagents, project and branch, tags, actions ("Remove" only for a background job, asking for a second click) with a short notice beside them. It is a window drag region, except the title. -->
<script lang="ts">
  import TitleEditor from "./TitleEditor.svelte";
  import SessionTags from "../shared/SessionTags.svelte";
  import { archiveAction } from "../../lib/sessions/labels/archive";
  import { removeAction } from "../../lib/sessions/labels/remove";
  import type { TitleRenamer } from "../../lib/sessions/labels/rename.svelte";
  import { sessionLampVariant } from "../../lib/sessions/model/lamp";
  import { shownBranch, stateLabel, type Session } from "../../lib/sessions/model/session";
  import { subagentsText } from "../../lib/sessions/model/subagents";
  import type { Notice } from "../../lib/ui/notice.svelte";
  import { relativeTime } from "../../lib/ui/time";

  let {
    session,
    now,
    notice = null,
    renamer,
    onopenineditor,
    onarchive,
    onremove,
    removing = false,
  }: {
    session: Session;
    now: number;
    /** What the last action did, or why it failed; the owner shows only this session's. */
    notice?: Pick<Notice, "text" | "error"> | null;
    /** "Rename" and the title field. */
    renamer: TitleRenamer;
    /** Actions stay disabled until a handler is given. */
    onopenineditor?: () => void;
    /** "Archive" / "Unarchive". */
    onarchive?: () => void;
    /** "Remove" / "Confirm remove" of a background-job session. */
    onremove?: () => void;
    /** The first click on "Remove" asked for a second one. */
    removing?: boolean;
  } = $props();

  const branch = $derived(shownBranch(session));
  const where = $derived(branch ? `${session.project}, branch ${branch}` : session.project);
  const state = $derived(`${stateLabel(session)} · ${relativeTime(session.since, now)}`);
  const subagents = $derived(subagentsText(session.subagents));
  const archive = $derived(archiveAction(session));
  const remove = $derived(removeAction(session, removing));
  const rename = () => renamer.start(session.id);
  const unavailable = "Not available yet";
</script>

{#snippet action(label: string, run: (() => void) | undefined, blocked: string | null = null)}
  <button
    type="button"
    disabled={!run || blocked !== null}
    title={run ? (blocked ?? undefined) : unavailable}
    onclick={() => run?.()}>{label}</button
  >
{/snippet}

<header class="header" data-tauri-drag-region="deep">
  <div class="text">
    <TitleEditor
      title={session.title}
      editing={renamer.editing === session.id}
      onstart={rename}
      onsave={(value) => void renamer.save(session, value)}
      oncancel={() => renamer.cancel()}
    />
    <p class="meta">
      <span
        class={`state numeric state--${sessionLampVariant(session)}`}
        title={session.error ?? undefined}>{state}</span
      >
      {#if subagents}
        <span class="subagents">{subagents}</span>
      {/if}
      <span>{where}</span>
      <SessionTags {session} />
    </p>
  </div>
  <div class="actions">
    {#if notice}
      <span
        class="notice ellipsis"
        class:notice--error={notice.error}
        role={notice.error ? "alert" : "status"}
        title={notice.text}>{notice.text}</span
      >
    {/if}
    {@render action("Open in VS Code", onopenineditor)}
    {@render action("Rename", rename)}
    {@render action(archive.label, onarchive, archive.blocked)}
    {#if remove}
      <button
        type="button"
        class:confirm={remove.confirming}
        disabled={!onremove || remove.blocked !== null}
        title={onremove ? remove.title : unavailable}
        onclick={() => onremove?.()}>{remove.label}</button
      >
    {/if}
  </div>
</header>

<style>
  .header {
    flex: none;
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: var(--space-4);
    height: var(--bar-height);
    padding: 0 var(--space-5);
    border-bottom: 1px solid var(--color-line);
  }

  .text {
    flex: 0 1 auto;
    min-width: 8em;
  }

  .meta {
    display: flex;
    align-items: center;
    gap: var(--space-2);
    margin-top: 1px;
    font-size: var(--text-sm);
    color: var(--color-muted);
    white-space: nowrap;
  }

  .state {
    font-weight: var(--weight-medium);
  }

  .state--wait {
    color: var(--color-amber);
  }

  .state--work {
    color: var(--color-cobalt);
  }

  .state--done {
    color: var(--color-done);
  }

  .state--idle {
    color: var(--color-mint);
  }

  .state--error {
    color: var(--color-signal);
  }

  .state--off,
  .state--unknown {
    color: var(--color-muted);
  }

  .actions {
    flex: 0 1 auto;
    min-width: 0;
    display: flex;
    align-items: center;
    gap: var(--space-2);
  }

  .notice {
    min-width: 0;
    max-width: 360px;
    font-size: var(--text-sm);
    color: var(--color-muted);
  }

  .notice--error {
    color: var(--color-signal);
  }

  .actions button {
    flex: none;
    font-size: var(--text-sm);
    padding: 5px 10px;
    border-radius: var(--radius-button);
    background: var(--color-panel);
  }

  .actions button:disabled {
    color: var(--color-muted);
  }

  .actions button.confirm {
    background: var(--color-signal);
    color: var(--color-graphite);
    font-weight: var(--weight-semibold);
  }
</style>
