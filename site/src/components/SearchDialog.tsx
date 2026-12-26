import { Search } from 'lucide-react';
import { useEffect, useMemo, useRef, useState } from 'react';
import { useNavigate } from 'react-router';
import { pages } from '../lib/content';

export function SearchDialog({ open, onClose }: { open: boolean; onClose: () => void }) {
  const [q, setQ] = useState('');
  const navigate = useNavigate();
  const inputRef = useRef<HTMLInputElement>(null);

  useEffect(() => {
    if (open) {
      setQ('');
      setTimeout(() => inputRef.current?.focus(), 0);
    }
  }, [open]);

  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (e.key === 'Escape') onClose();
    };
    if (open) addEventListener('keydown', onKey);
    return () => removeEventListener('keydown', onKey);
  }, [open, onClose]);

  const results = useMemo(() => {
    const needle = q.trim().toLowerCase();
    if (!needle) return [];
    return pages
      .map((p) => {
        const hay = `${p.title}\n${p.description}\n${p.text}`.toLowerCase();
        const i = hay.indexOf(needle);
        if (i < 0) return null;
        const snippet = p.text.slice(Math.max(0, i - 40), i + 80);
        return { page: p, snippet };
      })
      .filter((x): x is { page: (typeof pages)[number]; snippet: string } => x !== null)
      .slice(0, 8);
  }, [q]);

  if (!open) return null;
  return (
    <div className="fixed inset-0 z-50 flex items-start justify-center bg-black/50 px-4 pt-[12vh]" onClick={onClose}>
      <div
        className="w-full max-w-xl overflow-hidden rounded-xl border border-line-strong bg-surface shadow-2xl"
        onClick={(e) => e.stopPropagation()}
      >
        <div className="flex items-center gap-3 border-b border-line px-4">
          <Search size={18} className="text-fg-3" />
          <input
            ref={inputRef}
            value={q}
            onChange={(e) => setQ(e.target.value)}
            placeholder="Search the docs…"
            className="w-full bg-transparent py-4 text-fg outline-none placeholder:text-fg-3"
          />
          <kbd className="rounded border border-line bg-raised px-1.5 py-0.5 font-mono text-[11px] text-fg-3">Esc</kbd>
        </div>
        <ul className="max-h-[50vh] overflow-y-auto p-2">
          {q.trim() && results.length === 0 && (
            <li className="px-3 py-6 text-center text-sm text-fg-3">No results for “{q}”.</li>
          )}
          {results.map(({ page, snippet }) => (
            <li key={page.slug}>
              <button
                onClick={() => {
                  navigate(`/docs/${page.slug}`);
                  onClose();
                }}
                className="block w-full rounded-lg px-3 py-2.5 text-left hover:bg-raised"
              >
                <span className="block text-sm font-medium text-fg">{page.title}</span>
                <span className="mt-0.5 block truncate text-xs text-fg-3">{snippet}</span>
              </button>
            </li>
          ))}
        </ul>
      </div>
    </div>
  );
}
