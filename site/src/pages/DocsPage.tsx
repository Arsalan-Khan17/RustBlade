import { ChevronLeft, ChevronRight } from 'lucide-react';
import { useEffect, useRef } from 'react';
import { Link, useParams } from 'react-router';
import { Sidebar } from '../components/Sidebar';
import { TableOfContents } from '../components/TableOfContents';
import { pageBySlug, siblings } from '../lib/content';
import { NotFound } from './NotFound';

export function DocsPage() {
  const { slug = '' } = useParams();
  const page = pageBySlug(slug);
  const articleRef = useRef<HTMLDivElement>(null);

  useEffect(() => {
    if (page) document.title = `${page.title} — RustBlade`;
  }, [page]);

  // Add a copy button to each code block.
  useEffect(() => {
    const root = articleRef.current;
    if (!root) return;
    const figures = root.querySelectorAll<HTMLElement>('figure.code-figure');
    figures.forEach((fig) => {
      if (fig.querySelector('.copy-btn')) return;
      fig.style.position = 'relative';
      const btn = document.createElement('button');
      btn.className =
        'copy-btn absolute right-2 top-2 rounded-md border border-line bg-raised px-2 py-1 text-xs text-fg-3 opacity-0 transition hover:text-fg focus:opacity-100 group-hover:opacity-100';
      btn.textContent = 'Copy';
      btn.addEventListener('click', () => {
        const code = fig.querySelector('code')?.textContent ?? '';
        navigator.clipboard?.writeText(code).then(() => {
          btn.textContent = 'Copied';
          setTimeout(() => (btn.textContent = 'Copy'), 1500);
        });
      });
      fig.classList.add('group');
      fig.appendChild(btn);
    });
  }, [page]);

  if (!page) return <NotFound />;
  const { prev, next } = siblings(slug);

  return (
    <div className="mx-auto max-w-7xl px-4 sm:px-6">
      <div className="lg:grid lg:grid-cols-[15rem_minmax(0,1fr)_14rem] lg:gap-10">
        <aside className="hidden lg:block">
          <div className="sticky top-16 max-h-[calc(100dvh-4rem)] overflow-y-auto py-8 pr-2">
            <Sidebar />
          </div>
        </aside>

        <main id="content" className="min-w-0 py-8 lg:py-10">
          <details className="mb-6 rounded-lg border border-line bg-surface p-3 lg:hidden">
            <summary className="text-sm font-medium text-fg-2">Menu</summary>
            <div className="mt-3">
              <Sidebar />
            </div>
          </details>

          <p className="text-xs font-semibold uppercase tracking-wider text-accent">{page.group}</p>
          <h1 className="mt-2 text-3xl font-bold tracking-tight text-fg">{page.title}</h1>
          {page.description && <p className="mt-2 text-lg text-fg-3">{page.description}</p>}

          <article
            ref={articleRef}
            className="prose mt-8"
            dangerouslySetInnerHTML={{ __html: page.html }}
          />

          <nav className="mt-12 grid gap-3 border-t border-line pt-6 sm:grid-cols-2">
            {prev ? (
              <Link to={`/docs/${prev.slug}`} className="group rounded-lg border border-line p-4 hover:border-line-strong">
                <span className="flex items-center gap-1 text-xs text-fg-3"><ChevronLeft size={14} /> Previous</span>
                <span className="mt-1 block font-medium text-fg group-hover:text-accent">{prev.title}</span>
              </Link>
            ) : (
              <span />
            )}
            {next && (
              <Link to={`/docs/${next.slug}`} className="group rounded-lg border border-line p-4 text-right hover:border-line-strong sm:col-start-2">
                <span className="flex items-center justify-end gap-1 text-xs text-fg-3">Next <ChevronRight size={14} /></span>
                <span className="mt-1 block font-medium text-fg group-hover:text-accent">{next.title}</span>
              </Link>
            )}
          </nav>
        </main>

        <aside className="hidden lg:block">
          <div className="sticky top-16 max-h-[calc(100dvh-4rem)] overflow-y-auto py-10">
            <TableOfContents headings={page.headings} />
          </div>
        </aside>
      </div>
    </div>
  );
}

export default DocsPage;
