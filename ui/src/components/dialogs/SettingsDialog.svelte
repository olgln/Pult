<!-- The settings dialog: Option as Meta, the terminal renderer and notifications; Save, Cancel (or Esc), and why the last save failed. -->
<script lang="ts">
  import { untrack } from "svelte";
  import DialogActions from "./DialogActions.svelte";
  import Modal from "../shared/Modal.svelte";
  import type { Prefs } from "../../lib/backend/prefs";
  import { SettingsForm } from "../../lib/ui/settings.svelte";

  let {
    initial,
    error = null,
    onsave,
    onclose,
  }: {
    /** The preferences the draft starts from; read when the dialog opens. */
    initial: Readonly<Prefs>;
    /** Why the last save failed. */
    error?: string | null;
    /** Saves; resolves to false when it failed (`error` then says why). */
    onsave: (next: Prefs) => Promise<boolean>;
    /** Cancel, Esc, and a successful save; the owner removes the dialog. */
    onclose: () => void;
  } = $props();

  const uid = $props.id();
  const form = new SettingsForm(
    untrack(() => initial),
    (next) => onsave(next),
  );

  async function submit(event: SubmitEvent) {
    event.preventDefault();
    if (await form.submit()) onclose();
  }
</script>

<Modal title="Settings" {onclose}>
  <form onsubmit={submit}>
    <label class="check">
      <input type="checkbox" bind:checked={form.optionIsMeta} aria-describedby="{uid}-meta" />
      Option key is Meta in the terminal
    </label>
    <p class="hint" id="{uid}-meta">Off: Option types characters such as « » —</p>

    <fieldset aria-describedby="{uid}-renderer">
      <legend class="field-label">Terminal renderer</legend>
      <label class="check"><input type="radio" value="webgl" bind:group={form.renderer} />WebGL</label>
      <label class="check"><input type="radio" value="dom" bind:group={form.renderer} />DOM</label>
    </fieldset>
    <p class="hint" id="{uid}-renderer">
      Try DOM if glyphs look wrong. Applies to terminals opened from now on.
    </p>

    <label class="check">
      <input type="checkbox" bind:checked={form.notifications} />
      Notify when a session needs you
    </label>

    {#if error}<p class="error" role="alert">{error}</p>{/if}
    <DialogActions
      ready
      busy={form.busy}
      oncancel={onclose}
      label="Save"
      busyLabel="Saving…"
    />
  </form>
</Modal>

<style>
  fieldset {
    display: flex;
    gap: var(--space-4);
    margin: var(--space-4) 0 0;
    padding: 0;
    border: 0;
  }

  legend {
    padding: 0;
  }

  .check {
    display: flex;
    align-items: center;
    gap: var(--space-2);
  }

  .check input {
    margin: 0;
    accent-color: var(--color-cobalt);
  }

  .hint {
    margin: var(--space-1) 0 var(--space-3);
    padding-left: 21px;
    font-size: var(--text-sm);
    color: var(--color-muted);
  }

  fieldset + .hint {
    padding-left: 0;
  }

  .error {
    margin-top: var(--space-3);
    font-size: var(--text-sm);
    color: var(--color-amber);
  }
</style>
