# Laravel conformance

Renders the same Blade views with **real Laravel** and with **RustBlade**, and compares the HTML.

```sh
tests/laravel-conformance/run.sh            # needs Docker, git and Python 3
PYTHON=python tests/laravel-conformance/run.sh   # on Windows, if `python3` is the Store alias
```

1. Writes to `build/` the pages and data in `corpus.txt` and the small cases in `cases/*.txt` (see [Adding a case](#adding-a-case)), and copies 17 anonymous components from [laravel.io](https://github.com/laravelio/laravel.io) (MIT licence, Copyright (c) Dries Vints) at a fixed commit. Five icon components from the `blade-icons` package are replaced by the same stub in both engines.
2. Converts every `.blade.php` with `rustblade migrate --directive title --directive shout --if-directive disk` (the custom directives below). The corpus must convert fully: a `RUSTBLADE-TODO` fails the run. So it checks the migration tool as well as the engine.
3. Renders each `cases/<name>` view with `data/<name>.json`: RustBlade through `runner/`, and Laravel (`laravel/framework` 13.46.0 in a fresh `laravel/laravel` app, cached in the Docker volume `rustblade-laravel-app`) through `render.php`. Laravel gets JSON objects as PHP objects, so `$user->name` works as on a model. Both sides are set up the same way:
   - the environment is `staging` (`$app['env']`, `Builder::environment`), for `@env`;
   - two custom directives, `@title` (sets `$title`) and `@shout` (prints), registered with `Blade::directive` and with `Builder::assign_directive`/`directive`, and a custom condition, `@disk`, registered with `Blade::if` and `Builder::if_directive`;
   - for `@can`/`@auth`, Laravel has a signed-in user and `Gate::define` rules; RustBlade gets the same answers as a `Gate` in the case's data, under `__gate`, which Laravel ignores;
   - for `route()`, both register the same named routes with the same root (`https://example.com`);
   - for `@csrf`, `@session`, `old()` and `@error`, both set up the same session fixture: a fixed CSRF token, a `status` value, old input and an error bag. Laravel uses a real session and shared `$errors`; RustBlade registers helpers (`csrf_token`, `csrf_field`, `session`, `old`, `error`) that return the same values. `@vite` is not compared: its output needs a build manifest and depends on it, so it stays tested in Rust only.
4. Compares the outputs with `compare.py`. Each case is identical, equal apart from whitespace (RustBlade removes directive-only lines, D-8), equal as parsed HTML (the same tags, attribute values and text once entities are decoded), refused by both engines (both outputs are an error; the messages differ), or different. It prints each case that isn't identical, then the totals per topic. The run fails on a difference that isn't listed in `KNOWN`, or when a listed difference disappears.

The known differences are decisions, documented in `docs/COMPATIBILITY.md` §4, and listed with their reason in `KNOWN` in `compare.py`: `{!! !!}` doesn't print strings from data (D-1); and `@class`/`@style` escape what they print, and print a repeated class once.

Two things keep the engines' setup equal across hundreds of renders in one PHP process: `render.php` resets Laravel's view factory before each case (a case that fails inside a loop would otherwise leave its `$loop` for the next), and a case whose data has `"__arrays": true` gets PHP arrays instead of objects, for maps a view counts or loops over as arrays (`$loop->count` and `@each` need them). A case whose data has `"__fragment": "name"` renders only that `@fragment`, through Laravel's `View::fragment` and RustBlade's `RenderRequest::fragment`.

This run isn't part of the CI that runs on each push, because it needs PHP, Composer and network access; it runs weekly in `.github/workflows/scheduled.yml`. Run it after changing the renderer, the component code or `rustblade migrate`, and record the result in `docs/COMPATIBILITY.md` §4a.

## Adding a case

Write cases in **Blade** (PHP syntax): the RustBlade version comes from `rustblade migrate`.

**A small case** checks one construct. Add it to the topic's file in `cases/` (or a new `cases/<topic>.txt`):

```
=== loop-first {"items": ["a", "b"]}
@foreach($items as $item)
<p>{{ $loop->first ? 'first' : $item }}</p>
@endforeach
```

The line `=== <name> <data>` starts a case; `<data>` is a JSON object, optional when the case needs none. The case is rendered as the view `cases.<topic>--<name>`. Names are lowercase words joined by `-`. A line `=== views/<path>.blade.php` adds a whole file the topic's cases use, such as a partial or a component; keep them in a directory of the topic's own (`views/inc/`, `views/components/c/`). Text before the first `===` describes the file.

**A page** combines constructs, as an application's view does. Add to `corpus.txt` a view `=== views/cases/<name>.blade.php`, its data `=== data/<name>.json`, and any partials or components it uses.

A case where the engines disagree on purpose goes in `KNOWN` in `compare.py`, with the decision that explains it.
