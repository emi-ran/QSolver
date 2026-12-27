// Model output is untrusted: raw HTML is escaped, marked output goes through DOMPurify,
// and only KaTeX (trust: false) adds markup after that.
import DOMPurify from 'dompurify';
import katex from 'katex';
import 'katex/dist/katex.min.css';
import { Marked, type Tokens } from 'marked';

const OPEN = '\uE000';
const CLOSE = '\uE001';
let math: { tex: string; display: boolean }[] = [];

const escape = (text: string) =>
  text.replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/>/g, '&gt;').replace(/"/g, '&quot;');

function placeholder(tex: string, display: boolean) {
  math.push({ tex, display });
  return `${OPEN}${math.length - 1}${CLOSE}`;
}

const INLINE = /^\$\$([\s\S]+?)\$\$|^\$(?![\s$])((?:\\[\s\S]|[^\\$\n])+?)(?<!\s)\$(?!\d)/;
const BLOCK = /^ {0,3}\$\$([\s\S]+?)\$\$[ \t]*(?:\n|$)/;

const marked = new Marked({
  gfm: true,
  breaks: true,
  extensions: [
    {
      name: 'blockMath',
      level: 'block',
      tokenizer(src) {
        const match = BLOCK.exec(src);
        if (match) return { type: 'blockMath', raw: match[0], tex: match[1] };
        return undefined;
      },
      renderer: (token) => `<p>${placeholder((token as Tokens.Generic).tex, true)}</p>`,
    },
    {
      name: 'inlineMath',
      level: 'inline',
      start: (src) => {
        const index = src.indexOf('$');
        return index < 0 ? undefined : index;
      },
      tokenizer(src) {
        const match = INLINE.exec(src);
        if (!match) return undefined;
        return { type: 'inlineMath', raw: match[0], tex: match[1] ?? match[2], display: match[1] !== undefined };
      },
      renderer: (token) => {
        const { tex, display } = token as Tokens.Generic;
        return placeholder(tex, display);
      },
    },
  ],
  renderer: {
    html: ({ text }) => escape(text),
    image: ({ text }) => escape(text),
    // No command opens a browser, and a followed link would replace the app, so links are plain text.
    link({ tokens }) {
      return this.parser.parseInline(tokens);
    },
  },
});

const PURIFY = {
  ALLOWED_TAGS: [
    'p', 'br', 'hr', 'strong', 'em', 'del', 'code', 'pre', 'ul', 'ol', 'li', 'blockquote',
    'h1', 'h2', 'h3', 'h4', 'h5', 'h6', 'table', 'thead', 'tbody', 'tr', 'th', 'td',
  ],
  ALLOWED_ATTR: ['align', 'start'],
  ALLOW_DATA_ATTR: false,
  ALLOW_ARIA_ATTR: false,
};

const cache = new Map<string, string>();

function renderMath(tex: string, display: boolean) {
  const key = `${display ? 1 : 0}${tex}`;
  let html = cache.get(key);
  if (html === undefined) {
    html = katex.renderToString(tex, { displayMode: display, throwOnError: false, trust: false, strict: 'ignore', maxExpand: 200, maxSize: 20 });
    if (cache.size > 500) cache.clear();
    cache.set(key, html);
  }
  return html;
}

/** While text is still arriving, hold back a formula that has been opened but not closed. */
function withoutOpenMath(source: string) {
  let open = -1;
  let delimiter = '';
  let code = '';
  for (let i = 0; i < source.length; i++) {
    const char = source[i];
    if (char === '`' && open < 0) {
      let end = i;
      while (source[end] === '`') end++;
      const ticks = source.slice(i, end);
      if (!code) code = ticks;
      else if (code === ticks) code = '';
      i = end - 1;
    } else if (code) {
      if (char === '\n' && code.length < 3) code = '';
    } else if (char === '\\') {
      i++;
    } else if (char === '$') {
      const double = source[i + 1] === '$';
      if (open < 0) {
        if (double || !/\s/.test(source[i + 1] ?? '')) {
          open = i;
          delimiter = double ? '$$' : '$';
        }
      } else if (delimiter === '$' || double) {
        open = -1;
      }
      if (double) i++;
    } else if (char === '\n' && delimiter === '$') {
      open = -1;
    }
  }
  return open < 0 ? source : source.slice(0, open);
}

export function renderMarkdown(source: string, { inline = false, streaming = false } = {}): string {
  let text = source.replace(/[\uE000\uE001]/g, '');
  if (streaming) text = withoutOpenMath(text);
  math = [];
  const html = (inline ? marked.parseInline(text) : marked.parse(text)) as string;
  return DOMPurify.sanitize(html, PURIFY).replace(/\uE000(\d+)\uE001/g, (_, index: string) => {
    const item = math[Number(index)];
    return item ? renderMath(item.tex, item.display) : '';
  });
}

/** Fonts are fetched before the first formula is shown, so math never reflows. */
export async function preloadMathFonts() {
  const faces = [
    '1em KaTeX_Main', 'bold 1em KaTeX_Main', 'italic 1em KaTeX_Main', 'italic 1em KaTeX_Math',
    '1em KaTeX_AMS', '1em KaTeX_Size1', '1em KaTeX_Size2', '1em KaTeX_Size3', '1em KaTeX_Size4',
  ];
  const loading = Promise.allSettled(faces.map((face) => document.fonts.load(face)));
  await Promise.race([loading, new Promise((resolve) => setTimeout(resolve, 1500))]);
}
