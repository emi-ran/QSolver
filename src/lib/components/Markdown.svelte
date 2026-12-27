<script lang="ts">
  import { renderMarkdown } from '../markdown';

  let { source, inline = false, streaming = false }: { source: string; inline?: boolean; streaming?: boolean } = $props();
  const html = $derived(renderMarkdown(source, { inline, streaming }));
</script>

<!-- Sanitised in renderMarkdown. -->
{#if inline}<span class="markdown">{@html html}</span>{:else}<div class="markdown">{@html html}</div>{/if}
