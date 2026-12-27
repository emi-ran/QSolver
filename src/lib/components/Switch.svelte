<script lang="ts">
  let { checked, label, onchange }: { checked: boolean; label: string; onchange: (checked: boolean) => void } = $props();
</script>

<button type="button" role="switch" aria-checked={checked} aria-label={label} onclick={() => onchange(!checked)}>
  <span></span>
</button>

<style>
  button, button:hover:not(:disabled), button:active:not(:disabled) {
    flex: none; width: 36px; min-height: 20px; height: 20px; padding: 2px; justify-content: flex-start;
    border: 1px solid var(--muted); border-radius: 10px; background: var(--bg);
  }
  span { width: 14px; height: 14px; border-radius: 50%; background: var(--muted); transition: transform 120ms; }
  button[aria-checked='true'], button[aria-checked='true']:hover:not(:disabled), button[aria-checked='true']:active:not(:disabled) {
    background: var(--accent); border-color: var(--accent);
  }
  [aria-checked='true'] span { background: var(--bg); transform: translateX(16px); }
  @media (forced-colors: active) {
    span { background: ButtonText; }
    [aria-checked='true'] span { background: Highlight; }
  }
</style>
