import { Link } from 'react-router';

export function Footer() {
  return (
    <footer className="border-t border-line">
      <div className="mx-auto max-w-7xl px-4 py-10 sm:px-6">
        <div className="flex flex-col gap-6 sm:flex-row sm:items-start sm:justify-between">
          <div className="max-w-md">
            <p className="font-semibold text-fg">RustBlade</p>
            <p className="mt-2 text-sm leading-relaxed text-fg-3">
              Blade-inspired templates for Rust. An independent, unofficial project — inspired by{' '}
              <a href="https://laravel.com/docs/blade" target="_blank" rel="noreferrer" className="underline decoration-accent underline-offset-4 hover:text-fg-2">
                Laravel Blade
              </a>{' '}
              (created by Taylor Otwell and the Laravel community), and not affiliated with or endorsed by Laravel.
            </p>
          </div>
          <nav className="flex gap-10 text-sm">
            <div className="flex flex-col gap-2">
              <span className="font-medium text-fg-2">Docs</span>
              <Link to="/docs/getting-started" className="text-fg-3 hover:text-fg">Getting started</Link>
              <Link to="/docs/comparison" className="text-fg-3 hover:text-fg">vs Laravel Blade</Link>
              <Link to="/docs/results" className="text-fg-3 hover:text-fg">Results</Link>
            </div>
            <div className="flex flex-col gap-2">
              <span className="font-medium text-fg-2">Project</span>
              <a href="https://github.com/Arsalan-Khan17/RustBlade" target="_blank" rel="noreferrer" className="text-fg-3 hover:text-fg">GitHub</a>
              <a href="https://crates.io/crates/rustblade" target="_blank" rel="noreferrer" className="text-fg-3 hover:text-fg">crates.io</a>
            </div>
          </nav>
        </div>
        <p className="mt-8 border-t border-line pt-6 text-xs text-fg-3">
          © {new Date().getFullYear()} Arsalan Khan. Licensed MIT / Apache-2.0.
        </p>
      </div>
    </footer>
  );
}
