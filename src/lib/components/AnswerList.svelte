<script lang="ts">
  import type { Answer, QuestionKind } from '../types';
  import Markdown from './Markdown.svelte';

  let { answers, kind }: { answers: Answer[]; kind: QuestionKind | null } = $props();

  const single = $derived(answers.length === 1 ? answers[0] : null);
</script>

{#if single}
  <div class="single">
    {#if single.choice}<span class="letter">{single.choice}</span>{/if}
    {#if single.text.trim()}
      <span class={['text', { strong: !single.choice && kind !== 'open' }]}>
        <Markdown source={single.text} inline={kind !== 'open'} />
      </span>
    {/if}
  </div>
{:else}
  <ol>
    {#each answers as answer, index (index)}
      <li>
        <span class="number">{answer.label || index + 1}</span>
        {#if answer.choice}<span class="choice">{answer.choice}</span>{/if}
        {#if answer.text.trim()}
          <span class={['text', { strong: !answer.choice && kind !== 'open' }]}><Markdown source={answer.text} inline /></span>
        {/if}
      </li>
    {/each}
  </ol>
{/if}

<style>
  .single, li { display: flex; align-items: baseline; gap: 12px; }
  /* The first text line is centred on the letter, and both on the 32px buttons beside them. */
  .single { align-items: flex-start; }
  .letter + .text { padding: 5px 0 6px; }
  ol { margin: 0; padding: 0; list-style: none; display: grid; gap: 4px; }
  .letter { color: var(--accent); font-size: 26px; font-weight: 700; line-height: 32px; }
  .text { min-width: 0; line-height: 21px; }
  .strong { font-size: 18px; font-weight: 600; line-height: 28px; }
  .number { min-width: 16px; font-size: 12.5px; color: var(--muted); }
  .choice { color: var(--accent); font-size: 18px; font-weight: 700; }
</style>
