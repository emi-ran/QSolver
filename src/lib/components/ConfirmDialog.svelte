<script lang="ts">
  import { t } from '../i18n/index.svelte';
  import Modal from './Modal.svelte';

  interface Question { title: string; text: string; confirm: string }

  let question = $state<Question>({ title: '', text: '', confirm: '' });
  let modal: Modal;
  let answer: ((confirmed: boolean) => void) | undefined;
  let confirmed = false;

  export function ask(next: Question) {
    question = next;
    confirmed = false;
    modal.open();
    return new Promise<boolean>((resolve) => (answer = resolve));
  }

  function finish(result: boolean) {
    confirmed = result;
    modal.close();
  }
</script>

<Modal bind:this={modal} label={question.title} onclosed={() => answer?.(confirmed)}>
  <h2>{question.title}</h2>
  <p>{question.text}</p>
  <div class="buttons">
    <!-- svelte-ignore a11y_autofocus -->
    <button type="button" autofocus onclick={() => finish(false)}>{t('cancel')}</button>
    <button type="button" class="danger" onclick={() => finish(true)}>{question.confirm}</button>
  </div>
</Modal>

<style>
  p { margin: 8px 0 20px; color: var(--muted); overflow-wrap: anywhere; }
  .buttons { display: flex; justify-content: flex-end; gap: 8px; }
  .buttons button { min-width: 80px; }
</style>
