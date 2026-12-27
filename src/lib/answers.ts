import type { Answer } from './types';

const plain = (answer: Answer) => answer.text.trim() || answer.choice || '';

/** What "copy" puts on the clipboard: only the answer, one per line when there are several. */
export const copyValue = (answers: Answer[]) => answers.map(plain).join('\n');
