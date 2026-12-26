/**
 * Turns content/docs/*.md into a typed virtual module (`virtual:content`).
 * The UI never parses Markdown at runtime: pages arrive as HTML with headings
 * extracted for the table of contents, and a flat search index.
 */
import { readFileSync, readdirSync } from 'node:fs';
import { resolve } from 'node:path';
import hljs from 'highlight.js';
import { Marked, type Tokens } from 'marked';
import type { Plugin } from 'vite';

const DIR = resolve('content/docs');
const VIRTUAL = 'virtual:content';
const RESOLVED = '\0' + VIRTUAL;

const slugify = (s: string) =>
  s
    .toLowerCase()
    .replace(/<[^>]+>|`/g, '')
    .replace(/&[a-z]+;/g, '')
    .replace(/[^\p{L}\p{N}]+/gu, '-')
    .replace(/^-|-$/g, '');

const plain = (html: string) =>
  html
    .replace(/<[^>]+>/g, ' ')
    .replace(/&lt;/g, '<')
    .replace(/&gt;/g, '>')
    .replace(/&quot;/g, '"')
    .replace(/&#39;/g, "'")
    .replace(/&amp;/g, '&')
    .replace(/\s+/g, ' ')
    .trim();

// highlight.js language for a fenced block's info string.
function hlLang(lang: string): string | null {
  const l = lang.toLowerCase();
  if (l === 'blade' || l === 'html' || l === 'blade.rs') return 'xml';
  if (l === 'rs') return 'rust';
  if (hljs.getLanguage(l)) return l;
  return null;
}

interface Heading { depth: number; id: string; text: string }

export interface DocPage {
  slug: string;
  title: string;
  description: string;
  group: string;
  order: number;
  html: string;
  headings: Heading[];
  text: string;
}

let currentHeadings: Heading[] = [];

const marked = new Marked({
  gfm: true,
  renderer: {
    heading(token: Tokens.Heading) {
      const inner = this.parser.parseInline(token.tokens);
      if (token.depth === 1) return '';
      if (token.depth === 2 || token.depth === 3) {
        const id = slugify(inner);
        currentHeadings.push({ depth: token.depth, id, text: plain(inner) });
        return `<h${token.depth} id="${id}">${inner}<a class="anchor" href="#${id}" aria-label="Link to this section">#</a></h${token.depth}>`;
      }
      return `<h${token.depth}>${inner}</h${token.depth}>`;
    },
    code(token: Tokens.Code) {
      const lang = (token.lang ?? '').trim().split(/\s+/)[0] ?? '';
      const hl = hlLang(lang);
      const body = hl
        ? hljs.highlight(token.text, { language: hl }).value
        : token.text.replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/>/g, '&gt;');
      const caption = lang ? `<figcaption>${lang}</figcaption>` : '';
      return `<figure class="code-figure">${caption}<pre><code class="hljs">${body}</code></pre></figure>`;
    },
    link(token: Tokens.Link) {
      const ext = /^https?:/.test(token.href) ? ' target="_blank" rel="noreferrer"' : '';
      const title = token.title ? ` title="${token.title}"` : '';
      return `<a href="${token.href}"${title}${ext}>${this.parser.parseInline(token.tokens)}</a>`;
    },
    table(token: Tokens.Table) {
      const cell = (c: Tokens.TableCell, tag: string) => `<${tag}>${this.parser.parseInline(c.tokens)}</${tag}>`;
      const head = token.header.map((c) => cell(c, 'th')).join('');
      const rows = token.rows.map((r) => `<tr>${r.map((c) => cell(c, 'td')).join('')}</tr>`).join('');
      return `<div class="table-wrap" tabindex="0"><table><thead><tr>${head}</tr></thead><tbody>${rows}</tbody></table></div>`;
    },
  },
});

function parse(file: string): DocPage {
  const raw = readFileSync(resolve(DIR, file), 'utf8').replace(/\r\n/g, '\n');
  const fm = raw.match(/^---\n([\s\S]*?)\n---\n/);
  if (!fm) throw new Error(`${file}: missing front matter`);
  const meta = Object.fromEntries(
    fm[1]!.split('\n').filter(Boolean).map((l) => {
      const i = l.indexOf(':');
      return [l.slice(0, i).trim(), l.slice(i + 1).trim()];
    }),
  );
  const m = file.match(/^(\d+)-(.+)\.md$/);
  const order = m ? Number(m[1]) : 999;
  const slug = m ? m[2]! : file.replace(/\.md$/, '');
  currentHeadings = [];
  const body = raw.slice(fm[0].length);
  const html = marked.parse(body) as string;
  return {
    slug,
    title: meta.title ?? slug,
    description: meta.description ?? '',
    group: meta.group ?? 'Docs',
    order,
    html,
    headings: currentHeadings,
    text: plain(html),
  };
}

function build(): DocPage[] {
  return readdirSync(DIR)
    .filter((f) => f.endsWith('.md'))
    .map(parse)
    .sort((a, b) => a.order - b.order);
}

export function contentPlugin(): Plugin {
  return {
    name: 'rustblade-content',
    resolveId(id) {
      if (id === VIRTUAL) return RESOLVED;
    },
    load(id) {
      if (id !== RESOLVED) return;
      const pages = build();
      return `export const pages = ${JSON.stringify(pages)};\n`;
    },
    configureServer(server) {
      server.watcher.add(DIR);
      const reload = (file: string) => {
        if (file.replace(/\\/g, '/').includes('/content/docs/')) {
          const mod = server.moduleGraph.getModuleById(RESOLVED);
          if (mod) server.moduleGraph.invalidateModule(mod);
          server.ws.send({ type: 'full-reload' });
        }
      };
      server.watcher.on('add', reload);
      server.watcher.on('change', reload);
      server.watcher.on('unlink', reload);
    },
  };
}
