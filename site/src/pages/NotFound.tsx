import { Link } from 'react-router';

export function NotFound() {
  return (
    <main className="mx-auto flex min-h-[60vh] max-w-7xl flex-col items-center justify-center px-4 text-center">
      <p className="font-mono text-5xl font-semibold text-accent">{'{{ 404 }}'}</p>
      <h1 className="mt-4 text-2xl font-semibold text-fg">Page not found</h1>
      <p className="mt-2 text-fg-3">That page isn’t in the template.</p>
      <Link to="/" className="mt-6 rounded-lg bg-accent px-4 py-2 font-medium text-accent-ink">
        Back home
      </Link>
    </main>
  );
}
