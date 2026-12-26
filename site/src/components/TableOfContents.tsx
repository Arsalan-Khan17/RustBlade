import { useEffect, useState } from 'react';
import type { Heading } from '../lib/content';

export function TableOfContents({ headings }: { headings: Heading[] }) {
  const [active, setActive] = useState('');
  useEffect(() => {
    if (!headings.length) return;
    const obs = new IntersectionObserver(
      (entries) => {
        for (const e of entries) if (e.isIntersecting) setActive(e.target.id);
      },
      { rootMargin: '0px 0px -75% 0px' },
    );
    for (const h of headings) {
      const el = document.getElementById(h.id);
      if (el) obs.observe(el);
    }
    return () => obs.disconnect();
  }, [headings]);

  if (!headings.length) return null;
  return (
    <nav className="text-sm">
      <p className="mb-2 text-xs font-semibold uppercase tracking-wider text-fg-3">On this page</p>
      <ul className="space-y-1.5">
        {headings.map((h) => (
          <li key={h.id} style={{ paddingLeft: h.depth === 3 ? '0.75rem' : 0 }}>
            <a
              href={`#${h.id}`}
              className={active === h.id ? 'text-accent' : 'text-fg-3 hover:text-fg'}
            >
              {h.text}
            </a>
          </li>
        ))}
      </ul>
    </nav>
  );
}
