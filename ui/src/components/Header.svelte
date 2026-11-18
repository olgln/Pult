<!-- Session header above the terminal: title, state in words (error text in its tooltip), project and branch, actions. It is a window drag region. -->
<script lang="ts">
  import { lampVariant } from "../lib/lamp";
  import { placeTag, type Session } from "../lib/session";
  import { statusLabel } from "../lib/status";
  import { relativeTime } from "../lib/time";

  let {
    session,
    now,
    onopenineditor,
    onrename,
  }: {
    session: Session;
    now: number;
    /** Actions stay disabled until a handler is given. */
    onopenineditor?: () => void;
    onrename?: () => void;
  } = $props();

  const tag = $derived(placeTag(session.place));
  const where = $derived(
    session.branch ? `${session.project}, branch ${session.branch}` : session.project,
  );
  const state = $derived(`${statusLabel(session.status)} · ${relativeTime(session.since, now)}`);
  const unavailable = "Not available yet";
</script>

<header class="header" data-tauri-drag-region="deep">
  <div class="text">
    <h1 class="title">{session.title}</h1>
    <p class="meta">
      <span
        class={`state numeric state--${lampVariant(session.status)}`}
        title={session.error ?? undefined}>{state}</span
      >
      <span>{where}</span>
      {#if tag}<span class="tag">{tag}</span>{/if}
    </p>
  </div>
  <div class="actions">
    <button
      type="button"
      disabled={!onopenineditor}
      title={onopenineditor ? undefined : unavailable}
      onclick={() => onopenineditor?.()}>Open in VS Code</button
    >
    <button
      type="button"
      disabled={!onrename}
      title={onrename ? undefined : unavailable}
      onclick={() => onrename?.()}>Rename</button
    >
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
    min-width: 0;
  }

  .title {
    font-size: var(--text-lg);
    font-weight: var(--weight-semibold);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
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

  .state--off {
    color: var(--color-muted);
  }

  .tag {
    font-size: var(--text-xs);
    border: 1px solid var(--color-line);
    border-radius: var(--radius-tag);
    padding: 0 5px;
  }

  .actions {
    flex: none;
    display: flex;
    gap: var(--space-2);
  }

  .actions button {
    font-size: var(--text-sm);
    padding: 5px 10px;
    border-radius: var(--radius-button);
    background: var(--color-panel);
  }

  .actions button:disabled {
    color: var(--color-muted);
  }
</style>
