import { ArrowRight, Check, Gauge, PlugZap, Rocket, ShieldCheck } from 'lucide-react';
import { useEffect } from 'react';
import { Link } from 'react-router';

const CODE = `use rustblade::{RustBlade, context};

// resources/views/welcome.blade.rs:
//   <h1>Hello, {{ user.name }}</h1>
let engine = RustBlade::new("resources/views");
let html = engine.render("welcome", &context! { user })?;
assert_eq!(html, "<h1>Hello, Taylor</h1>\\n");`;

const PROVIDER = `// In your app's ApplicationBuilder setup — the configure()
// function (e.g. src/lib.rs), where you add providers:
Application::configure()
    .with_providers(|p| p.add(rustblade_laravel::RustBladeServiceProvider));

// Then in any route or controller:
view("users.index", data! { users })`;

function Code({ children }: { children: string }) {
  return (
    <pre className="overflow-x-auto rounded-xl border border-line bg-surface p-4 font-mono text-[0.8125rem] leading-relaxed text-fg">
      <code>{children}</code>
    </pre>
  );
}

const features = [
  { icon: Check, title: 'Blade syntax, Rust underneath', body: 'Write {{ user.name.to_uppercase() }}, not strtoupper($user->name). Directives, components, slots, layouts and stacks work as in Blade.' },
  { icon: ShieldCheck, title: 'Byte-for-byte Blade output', body: '505 of 523 conformance cases render identically to Laravel 13.46; the rest are refused by both engines or documented security differences.' },
  { icon: Gauge, title: 'Two modes', body: 'Runtime templates are interpreted, with hot reload. Compiled templates turn into Rust at build time, so {{ }} takes any Rust expression — 3–5× MiniJinja.' },
  { icon: ShieldCheck, title: 'Safe by default', body: 'Every {{ }} is escaped; {!! !!} takes only trusted HTML; no code execution or filesystem access from templates. Verified in three browsers.' },
  { icon: PlugZap, title: 'Framework-ready', body: 'Register once in Laravel Rust and view(..) just works. Thin adapters for Axum and Actix Web too.' },
  { icon: Rocket, title: 'A migration path', body: 'rustblade migrate converts .blade.php to .blade.rs; check and report show what is left.' },
];

export function Home() {
  useEffect(() => {
    document.title = 'RustBlade — Blade templates for Rust';
  }, []);
  return (
    <main id="content">
      {/* Hero */}
      <section className="relative overflow-hidden border-b border-line">
        <div
          className="pointer-events-none absolute inset-x-0 top-0 h-[420px]"
          style={{ background: 'radial-gradient(55% 60% at 50% 0%, var(--accent-wash), transparent 70%)' }}
        />
        <div className="relative mx-auto max-w-7xl px-4 py-20 sm:px-6 sm:py-28">
          <div className="grid items-center gap-12 lg:grid-cols-2">
            <div>
              <span className="inline-flex items-center gap-2 rounded-full border border-line bg-surface px-3 py-1 text-xs text-fg-2">
                <span className="size-1.5 rounded-full bg-accent" /> 1.0.0-rc.1 — language frozen for 1.0
              </span>
              <h1 className="mt-5 text-5xl font-extrabold leading-[1.05] tracking-tight text-fg sm:text-6xl">
                Blade templates,
                <br />
                <span className="text-accent">for Rust.</span>
              </h1>
              <p className="mt-5 max-w-lg text-lg text-fg-2">
                Laravel Blade's syntax and components, with Rust expressions and byte-for-byte Blade output. No PHP.
              </p>
              <div className="mt-8 flex flex-wrap gap-3">
                <Link to="/docs/getting-started" className="inline-flex items-center gap-2 rounded-lg bg-accent px-5 py-2.5 font-semibold text-accent-ink hover:brightness-110">
                  Get started <ArrowRight size={18} />
                </Link>
                <Link to="/docs/comparison" className="rounded-lg border border-line-strong px-5 py-2.5 font-medium text-fg hover:bg-surface">
                  vs Laravel Blade
                </Link>
              </div>
            </div>
            <Code>{CODE}</Code>
          </div>
        </div>
      </section>

      {/* Register once */}
      <section className="border-b border-line">
        <div className="mx-auto max-w-7xl px-4 py-16 sm:px-6">
          <div className="grid gap-10 lg:grid-cols-2 lg:items-center">
            <div>
              <h2 className="text-2xl font-bold tracking-tight text-fg">The usual way: register once</h2>
              <p className="mt-3 text-fg-2">
                RustBlade is built to be a drop-in Blade for <a href="https://github.com/laravel/rust-framework" target="_blank" rel="noreferrer" className="underline decoration-accent underline-offset-4">Laravel Rust</a>. Register one service provider, and from then on <code className="rounded bg-raised px-1 py-0.5 font-mono text-[0.85em]">view(..)</code> renders <code className="rounded bg-raised px-1 py-0.5 font-mono text-[0.85em]">.blade.rs</code> views exactly like Blade — nothing to wire up per view.
              </p>
              <Link to="/docs/getting-started" className="mt-5 inline-flex items-center gap-1 font-medium text-accent hover:underline">
                Getting started <ArrowRight size={16} />
              </Link>
            </div>
            <Code>{PROVIDER}</Code>
          </div>
        </div>
      </section>

      {/* Features */}
      <section className="border-b border-line">
        <div className="mx-auto max-w-7xl px-4 py-16 sm:px-6">
          <div className="grid gap-5 sm:grid-cols-2 lg:grid-cols-3">
            {features.map((f) => (
              <div key={f.title} className="rounded-xl border border-line bg-surface p-5">
                <div className="grid size-9 place-items-center rounded-lg bg-accent-wash text-accent">
                  <f.icon size={18} />
                </div>
                <h3 className="mt-4 font-semibold text-fg">{f.title}</h3>
                <p className="mt-1.5 text-sm leading-relaxed text-fg-3">{f.body}</p>
              </div>
            ))}
          </div>
        </div>
      </section>

      {/* Credit */}
      <section>
        <div className="mx-auto max-w-3xl px-4 py-16 text-center sm:px-6">
          <h2 className="text-xl font-bold text-fg">Credit &amp; independence</h2>
          <p className="mt-3 text-fg-2">
            RustBlade is <strong className="text-fg">inspired by <a href="https://laravel.com/docs/blade" target="_blank" rel="noreferrer" className="underline decoration-accent underline-offset-4">Laravel Blade</a></strong>, created by <a href="https://github.com/taylorotwell" target="_blank" rel="noreferrer" className="underline decoration-accent underline-offset-4">Taylor Otwell</a> and the Laravel community — all credit for Blade's design is theirs. RustBlade is an <strong className="text-fg">independent, unofficial project</strong>, not affiliated with, endorsed by, or sponsored by Laravel. "Laravel" and "Blade" are used only to describe compatibility; trademarks belong to their owners.
          </p>
        </div>
      </section>
    </main>
  );
}
