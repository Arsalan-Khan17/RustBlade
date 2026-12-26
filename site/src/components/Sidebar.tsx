import { NavLink } from 'react-router';
import { nav } from '../lib/content';

export function Sidebar({ onNavigate }: { onNavigate?: () => void }) {
  return (
    <nav className="text-sm">
      {nav.map((group) => (
        <div key={group.group} className="mb-6">
          <p className="mb-2 px-3 text-xs font-semibold uppercase tracking-wider text-fg-3">{group.group}</p>
          <ul className="space-y-0.5">
            {group.pages.map((p) => (
              <li key={p.slug}>
                <NavLink
                  to={`/docs/${p.slug}`}
                  onClick={onNavigate}
                  className={({ isActive }) =>
                    `block rounded-md px-3 py-1.5 ${
                      isActive
                        ? 'bg-accent-wash font-medium text-accent'
                        : 'text-fg-2 hover:bg-surface hover:text-fg'
                    }`
                  }
                >
                  {p.title}
                </NavLink>
              </li>
            ))}
          </ul>
        </div>
      ))}
    </nav>
  );
}
