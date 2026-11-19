<!-- Session header above the terminal: title, state in words (error text in its tooltip), working subagents, project and branch, tags, actions with a short notice beside them. It is a window drag region. -->
<script lang="ts">
  import SessionTags from "../shared/SessionTags.svelte";
  import { sessionLampVariant } from "../../lib/sessions/model/lamp";
  import { shownBranch, stateLabel, type Session } from "../../lib/sessions/model/session";
  import { subagentsText } from "../../lib/sessions/model/subagents";
  import type { EditorNotice } from "../../lib/sessions/open/editor.svelte";
  import { relativeTime } from "../../lib/ui/time";

  let {
    session,
    now,
    notice = null,
    onopenineditor,
    onrename,
  }: {
    session: Session;
    now: number;
    /** What the last action did, or why it failed; the owner shows only this session's. */
    notice?: Pick<EditorNotice, "text" | "error"> | null;
    /** Actions stay disabled until a handler is given. */
    onopenineditor?: () => void;
    onrename?: () => void;
  } = $props();

  const branch = $derived(shownBranch(session));
  const where = $derived(branch ? `${session.project}, branch ${branch}` : session.project);
  const state = $derived(`${stateLabel(session)} · ${relativeTime(session.since, now)}`);
  const subagents = $derived(subagentsText(session.subagents));
  const unavailable = "Not available yet";
</script>

{#snippet action(label: string, run: (() => void) | undefined)}
  <button type="button" disabled={!run} title={run ? undefined : unavailable} onclick={() => run?.()}
    >{label}</button
  >
{/snippet}

<header class="header" data-tauri-drag-region="deep">
  <div class="text">
    <h1 class="title ellipsis">{session.title}</h1>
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
    {@render action("Rename", onrename)}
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

  .title {
    font-size: var(--text-lg);
    font-weight: var(--weight-semibold);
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

  .state--done,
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
</style>
