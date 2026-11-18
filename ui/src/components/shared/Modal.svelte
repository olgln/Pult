<!-- A modal dialog over a scrim: labelled by its title, focus starts on its first stop and returns on close, Tab stays inside, Escape closes. -->
<script lang="ts">
  import { onMount, type Snippet } from "svelte";
  import { tabStops, trapTab } from "../../lib/ui/focus";

  let {
    title,
    onclose,
    children,
  }: {
    /** The heading, which is also the dialog's accessible name. */
    title: string;
    /** Escape asks to close; the owner removes the dialog. */
    onclose: () => void;
    children: Snippet;
  } = $props();

  const uid = $props.id();
  let panel: HTMLDivElement;

  onMount(() => {
    // Focus goes back where it was (e.g. the button that opened it) when the dialog closes.
    const previous = document.activeElement as HTMLElement;
    tabStops(panel)[0]?.focus();
    return () => previous.focus();
  });

  function onkeydown(event: KeyboardEvent) {
    if (event.key === "Escape") {
      event.preventDefault();
      onclose();
    } else {
      trapTab(event, panel);
    }
  }
</script>

<svelte:window {onkeydown} />

<div class="backdrop">
  <div
    class="dialog"
    role="dialog"
    aria-modal="true"
    aria-labelledby="{uid}-title"
    bind:this={panel}
  >
    <h2 id="{uid}-title">{title}</h2>
    {@render children()}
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
</style>
