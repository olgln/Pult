<!-- The small tags of a session (where it runs, "2 processes", "Unknown"), each with its explanation as a tooltip. -->
<script lang="ts">
  import type { Session } from "../../lib/sessions/model/session";
  import { sessionTags } from "../../lib/sessions/model/tags";

  let { session }: { session: Session } = $props();

  const tags = $derived(sessionTags(session));
</script>

{#each tags as tag (tag.text)}
  <span class="tag" class:warn={tag.warn} title={tag.tooltip}>{tag.text}</span>
{/each}

<style>
  .tag {
    flex: none;
    font-size: var(--text-xs);
    color: var(--color-muted);
    border: 1px solid var(--color-line);
    border-radius: var(--radius-tag);
    padding: 0 5px;
    white-space: nowrap;
  }

  .warn {
    color: var(--color-amber);
    border-color: currentColor;
  }
</style>
