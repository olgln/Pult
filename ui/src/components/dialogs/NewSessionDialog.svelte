<!-- The "New session" dialog: pick a recent folder or one from the system picker, add launch options, start. -->
<script lang="ts">
  import DialogActions from "./DialogActions.svelte";
  import FolderList from "./FolderList.svelte";
  import LaunchOptions from "./LaunchOptions.svelte";
  import StartNotes from "./StartNotes.svelte";
  import Modal from "../shared/Modal.svelte";
  import { pickFolder } from "../../lib/backend/folder";
  import { NewSessionForm } from "../../lib/sessions/new/form.svelte";
  import type { Folder } from "../../lib/sessions/new/folders";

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

  const form = new NewSessionForm({
    folders: () => folders,
    start: (cwd, extra) => onstart(cwd, extra),
    pick: () => pick(),
  });
</script>

<Modal title="New session" {onclose}>
  <form
    onsubmit={(event) => {
      event.preventDefault();
      void form.start();
    }}
  >
    <FolderList
      folders={form.shown}
      index={form.index}
      onchoose={(cwd) => form.choose(cwd)}
      onsubmit={() => void form.start()}
    />
    <button type="button" class="button button-secondary choose" onclick={() => form.pickFolder()}>
      Choose folder…
    </button>

    <LaunchOptions bind:value={form.options} oninput={() => form.edited()} />
    <StartNotes split={form.split} warnings={form.warnings} message={form.message} />
    <DialogActions ready={form.request !== null} busy={form.busy} oncancel={onclose} />
  </form>
</Modal>

<style>
  .choose {
    margin: var(--space-2) 0 var(--space-4);
  }
</style>
