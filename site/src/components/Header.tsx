import { Search } from 'lucide-react';
import { Link } from 'react-router';
import { GitHubIcon, Logo } from './Logo';
import { ThemeToggle } from './ThemeToggle';

export function Header({ onSearch }: { onSearch: () => void }) {
  return (
    <header className="sticky top-0 z-40 border-b border-line bg-bg/85 backdrop-blur">
      <div className="mx-auto flex h-16 max-w-7xl items-center gap-4 px-4 sm:px-6">
        <Link to="/" className="shrink-0" aria-label="RustBlade home">
          <Logo />
        </Link>
        <nav className="ml-3 hidden items-center gap-5 text-sm text-fg-2 md:flex">
          <Link to="/docs/introduction" className="hover:text-fg">Docs</Link>
          <Link to="/docs/comparison" className="hover:text-fg">vs Blade</Link>
          <Link to="/docs/results" className="hover:text-fg">Results</Link>
        </nav>
        <div className="ml-auto flex items-center gap-2">
          <button
            onClick={onSearch}
            className="flex items-center gap-2 rounded-lg border border-line px-2.5 py-2 text-sm text-fg-3 hover:border-line-strong hover:text-fg-2"
          >
            <Search size={16} />
            <span className="hidden sm:inline">Search</span>
            <kbd className="hidden rounded border border-line bg-raised px-1.5 py-0.5 font-mono text-[11px] sm:inline">⌘K</kbd>
          </button>
          <a
            href="https://github.com/Arsalan-Khan17/RustBlade"
            target="_blank"
            rel="noreferrer"
            aria-label="RustBlade on GitHub"
            className="grid size-9 place-items-center rounded-lg border border-line text-fg-2 hover:border-line-strong hover:text-fg"
          >
            <GitHubIcon />
          </a>
          <ThemeToggle />
        </div>
      </div>
    </header>
  );
}
