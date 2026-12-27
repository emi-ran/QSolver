<script lang="ts" generics="T extends string">
  let { label, value, options, onchange, title }: {
    label: string;
    value: T;
    options: readonly { value: T; label: string; lang?: string }[];
    onchange: (value: T) => void;
    title?: string;
  } = $props();

  const name = $props.id();
  const index = $derived(Math.max(0, options.findIndex((option) => option.value === value)));
</script>

<div class="segments" role="radiogroup" aria-label={label} {title} style:--count={options.length} style:--index={index}>
  <span class="thumb" aria-hidden="true"></span>
  {#each options as option (option.value)}
    <label>
      <input type="radio" {name} checked={value === option.value} onchange={() => onchange(option.value)} />
      <span lang={option.lang}>{option.label}</span>
    </label>
  {/each}
</div>

<style>
  .segments {
    position: relative; display: inline-grid; grid-auto-flow: column; grid-auto-columns: 1fr; flex: none;
    padding: 2px; border: 1px solid var(--line); border-radius: 8px; background: var(--well);
  }
  .thumb {
    position: absolute; top: 2px; bottom: 2px; left: 2px;
    width: calc((100% - 4px) / var(--count)); translate: calc(var(--index) * 100%) 0;
    border-radius: 6px; background: var(--raised);
    box-shadow: 0 0 0 1px var(--line-strong), 0 1px 2px rgb(0 0 0 / 0.14);
    transition: translate 160ms cubic-bezier(0.2, 0, 0, 1);
  }
  label { position: relative; cursor: pointer; }
  input { position: absolute; margin: 0; opacity: 0; pointer-events: none; }
  label span { display: block; padding: 0 12px; line-height: 26px; border-radius: 6px; text-align: center; white-space: nowrap; color: var(--muted); transition: color 120ms; }
  label:hover span, input:checked + span { color: var(--ink); }
  input:focus-visible + span { outline: 2px solid var(--accent); outline-offset: 0; }
  @media (forced-colors: active) {
    .thumb { display: none; }
    input:checked + span { background: Highlight; color: HighlightText; forced-color-adjust: none; }
  }
</style>
