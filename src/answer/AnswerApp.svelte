<script lang="ts">
  import { onMount } from 'svelte';
  import { call, on } from '../lib/api';
  import type { SolveState } from '../lib/types';
  import Bar from './Bar.svelte';

  let solve = $state.raw<SolveState | null>(null);

  onMount(() => {
    let received = false;
    let stop: (() => void) | undefined;
    void (async () => {
      stop = await on('solve-state', (next) => {
        received = true;
        solve = next;
      });
      const current = await call('get_solve_state');
      if (!received) solve = current;
    })();
    return () => stop?.();
  });
</script>

<!-- A new solve id recreates the bar, so nothing of the previous answer survives. -->
{#if solve}
  {#key solve.id}
    <Bar {solve} />
  {/key}
{/if}
