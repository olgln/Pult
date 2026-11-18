<!-- The "New session" dialog: pick a recent folder or one from the system picker, add launch options, start. -->
<script lang="ts">
  import { onMount } from "svelte";
  import { pickFolder } from "../lib/folder";
  import { trapTab } from "../lib/focus";
  import { moveIndex } from "../lib/listbox";
  import { launchWarnings, shortPath, splitArgs, withFolder, type Folder } from "../lib/sessions/new";
  import { errorText } from "../lib/terminal/mount";

  let {
    folders,
    onstart,
    onclose,
    pick = pickFolder,
  }: {
    /** Recent folders, most recent first. */
    folders: Folder[];
    /**
     * Starts a session in `cwd` with the extra arguments. Resolves to null when it started
     * (the dialog is then closed by its owner), or to why it did not.
     */
    onstart: (cwd: string, extra: string[]) => Promise<string | null>;
    onclose: () => void;
    /** The system folder picker; tests replace it. */
    pick?: () => Promise<string | null>;
  } = $props();

  const uid = $props.id();
  const optionId = (i: number) => `${uid}-f${i}`;

  let panel: HTMLDivElement;
  let listbox = $state<HTMLUListElement>();
  let chooser: HTMLButtonElement;

  /** A folder from the picker; listed first when it is not a recent one. */
  let picked = $state<string | null>(null);
  let chosen = $state<string | null>(null);
  let options = $state("");
  let busy = $state(false);
  /** Why the last start (or the picker) failed. */
  let message = $state<string | null>(null);

  const shown = $derived(withFolder(folders, picked));
  const index = $derived(shown.findIndex((f) => f.cwd === chosen));
  const folder = $derived(index >= 0 ? shown[index]! : null);
  const split = $derived(splitArgs(options));
  const warnings = $derived(split.ok ? launchWarnings(split.args) : []);
  /** What Start sends, or null while a folder is missing or the options are not usable. */
  const request = $derived.by(() => {
    if (folder === null || !split.ok || warnings.some((w) => w.blocking)) return null;
    return { cwd: folder.cwd, extra: split.args };
  });

  onMount(() => {
    // Focus goes back where it was (the "New session" button) when the dialog closes.
    const previous = document.activeElement as HTMLElement;
    (listbox ?? chooser).focus();
    return () => previous.focus();
  });

  function choose(cwd: string) {
    chosen = cwd;
    message = null;
  }

  async function start() {
    const ready = request;
    if (ready === null || busy) return;
    busy = true;
    message = null;
    try {
      message = await onstart(ready.cwd, ready.extra);
    } catch (error) {
      message = `Could not start the session: ${errorText(error)}`;
    } finally {
      busy = false;
    }
  }

  async function choosePicked() {
    try {
      const path = await pick();
      if (path === null) return;
      picked = path;
      choose(path);
    } catch (error) {
      message = `Could not open the folder picker: ${errorText(error)}`;
    }
  }

  /** A click on an option chooses it (the list itself takes focus). */
  function onlistclick(event: MouseEvent) {
    const option = (event.target as Element).closest<HTMLElement>("[data-cwd]");
    if (option) choose(option.dataset.cwd!);
  }

  function onlistkey(event: KeyboardEvent) {
    if (event.key === "Enter") {
      event.preventDefault();
      void start();
      return;
    }
    const next = moveIndex(index >= 0 ? index : null, shown.length, event.key);
    if (next === null) return;
    event.preventDefault();
    choose(shown[next]!.cwd);
  }

  function onwindowkey(event: KeyboardEvent) {
    if (event.key === "Escape") {
      event.preventDefault();
      onclose();
    } else {
      trapTab(event, panel);
    }
  }
</script>

<svelte:window onkeydown={onwindowkey} />

<div class="backdrop">
  <div
    class="dialog"
    role="dialog"
    aria-modal="true"
    aria-labelledby="{uid}-title"
    bind:this={panel}
  >
    <h2 id="{uid}-title">New session</h2>
    <form
      onsubmit={(event) => {
        event.preventDefault();
        void start();
      }}
    >
      <span class="label" id="{uid}-folders">Folder</span>
      {#if shown.length > 0}
        <ul
          class="folders"
          role="listbox"
          tabindex="0"
          aria-labelledby="{uid}-folders"
          aria-activedescendant={index >= 0 ? optionId(index) : undefined}
          bind:this={listbox}
          onkeydown={onlistkey}
          onclick={onlistclick}
        >
          {#each shown as item, i (item.cwd)}
            <li
              id={optionId(i)}
              role="option"
              aria-selected={i === index}
              class:selected={i === index}
              title={item.cwd}
              data-cwd={item.cwd}
            >
              <span class="project">{item.project}</span>
              <span class="path">{shortPath(item.cwd)}</span>
            </li>
          {/each}
        </ul>
      {:else}
        <p class="none">No recent folders.</p>
      {/if}
      <button type="button" class="secondary choose" bind:this={chooser} onclick={choosePicked}>
        Choose folder…
      </button>

      <label class="label" for="{uid}-options">Launch options</label>
      <input
        id="{uid}-options"
        class="options"
        type="text"
        placeholder="e.g. --model opus"
        autocomplete="off"
        autocapitalize="off"
        spellcheck="false"
        bind:value={options}
        oninput={() => (message = null)}
      />

      <div class="notes" aria-live="polite">
        {#if !split.ok}<p class="warn">{split.error}</p>{/if}
        {#each warnings as warning (warning.text)}<p class="warn">{warning.text}</p>{/each}
        {#if message}<p class="warn" role="alert">{message}</p>{/if}
      </div>

      <div class="actions">
        <button type="button" class="secondary" onclick={onclose}>Cancel</button>
        <button type="submit" class="start" disabled={request === null || busy} aria-busy={busy}>
          {busy ? "Starting…" : "Start"}
        </button>
      </div>
    </form>
  </div>
</div>

<style>
  .backdrop {
    position: fixed;
    inset: 0;
    z-index: 10;
    display: grid;
    justify-items: center;
    align-items: start;
    padding-top: 12vh;
    background: var(--color-scrim);
  }

  .dialog {
    width: min(460px, calc(100vw - 2 * var(--space-4)));
    padding: var(--space-4);
    border: 1px solid var(--color-line);
    border-radius: var(--radius-card);
    background: var(--color-graphite);
    box-shadow: 0 12px 40px var(--color-scrim);
  }

  h2 {
    margin-bottom: var(--space-3);
    font-size: var(--text-lg);
    font-weight: var(--weight-semibold);
  }

  .label {
    display: block;
    margin-bottom: var(--space-1);
    font-size: var(--text-sm);
    color: var(--color-muted);
  }

  /* At most nine rows (eight recent and a picked folder): no scrolling needed. */
  .folders {
    padding: 2px;
    border-radius: var(--radius-row);
  }

  .folders li {
    display: flex;
    align-items: baseline;
    gap: var(--space-2);
    padding: 6px var(--space-2);
    border-radius: var(--radius-row);
  }

  .folders li:hover {
    background: var(--color-hover);
  }

  .folders li.selected {
    background: var(--color-panel);
    box-shadow: inset 2px 0 0 var(--color-cobalt);
  }

  .project {
    flex: none;
    max-width: 50%;
    font-weight: var(--weight-medium);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .path {
    min-width: 0;
    font-size: var(--text-sm);
    color: var(--color-muted);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .none {
    padding: 6px 0;
    color: var(--color-muted);
  }

  button {
    padding: 5px 12px;
    border-radius: var(--radius-button);
    font-size: var(--text-sm);
  }

  .secondary {
    background: var(--color-panel);
  }

  .secondary:hover {
    background: var(--color-line);
  }

  .choose {
    margin: var(--space-2) 0 var(--space-4);
  }

  .options {
    width: 100%;
    padding: 7px 10px;
    border: 0;
    border-radius: var(--radius-row);
    background: var(--color-panel);
    font: var(--text-md) var(--font-mono);
    user-select: text;
    -webkit-user-select: text;
  }

  .options::placeholder {
    color: var(--color-muted);
  }

  .notes {
    margin-top: var(--space-2);
    font-size: var(--text-sm);
  }

  .warn {
    margin-top: var(--space-1);
    color: var(--color-amber);
  }

  .actions {
    display: flex;
    justify-content: flex-end;
    gap: var(--space-2);
    margin-top: var(--space-4);
  }

  .start {
    background: var(--color-cobalt);
    color: var(--color-graphite);
    font-weight: var(--weight-semibold);
  }

  .start:disabled {
    background: var(--color-panel);
    color: var(--color-muted);
    font-weight: inherit;
  }
</style>
