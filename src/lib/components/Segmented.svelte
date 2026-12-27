<script lang="ts" generics="T extends string">
  let { label, value, options, onchange }: {
    label: string;
    value: T;
    options: readonly { value: T; label: string; lang?: string }[];
    onchange: (value: T) => void;
  } = $props();

  const name = $props.id();
</script>

<fieldset>
  <legend>{label}</legend>
  <div>
    {#each options as option (option.value)}
      <label>
        <input type="radio" {name} checked={value === option.value} onchange={() => onchange(option.value)} />
        <span lang={option.lang}>{option.label}</span>
      </label>
    {/each}
  </div>
</fieldset>

<style>
  fieldset { display: flex; flex-wrap: wrap; align-items: center; justify-content: space-between; gap: 8px 16px; min-height: 32px; margin: 0; padding: 0; border: 0; }
  legend { float: left; padding: 0; }
  div { display: flex; border: 1px solid var(--line); border-radius: 6px; }
  label { position: relative; cursor: pointer; }
  input { position: absolute; opacity: 0; pointer-events: none; }
  span { display: block; padding: 4px 12px; min-height: 30px; border-radius: 5px; color: var(--muted); transition: background-color 120ms, color 120ms; }
  label:hover span { color: var(--ink); background: var(--subtle); }
  input:checked + span { background: var(--ink); color: var(--bg); }
  input:focus-visible + span { outline: 2px solid var(--accent); outline-offset: 2px; }
  @media (forced-colors: active) {
    input:checked + span { background: Highlight; color: HighlightText; }
  }
</style>
