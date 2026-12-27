<script lang="ts">
  let { checked, label, onchange }: { checked: boolean; label: string; onchange: (checked: boolean) => void } = $props();
</script>

<button type="button" role="switch" aria-checked={checked} aria-label={label} onclick={() => onchange(!checked)}>
  <span></span>
</button>

<style>
  button {
    flex: none; width: 34px; min-height: 20px; height: 20px; padding: 0 3px; justify-content: flex-start;
    border: 1px solid var(--muted); border-radius: 10px; background: transparent;
  }
  span { width: 12px; height: 12px; border-radius: 50%; background: var(--muted); transition: translate 140ms cubic-bezier(0.2, 0, 0, 1), background-color 140ms; }
  button[aria-checked='true'] { border-color: var(--accent); background: var(--accent); }
  [aria-checked='true'] span { background: var(--on-accent); translate: 14px 0; }
  @media (forced-colors: active) {
    span { background: ButtonText; }
    [aria-checked='true'] span { background: Highlight; }
  }
</style>
