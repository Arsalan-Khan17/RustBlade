# Laravel conformance

Renders the same Blade views with **real Laravel** and with **RustBlade**, and compares the HTML.

```sh
tests/laravel-conformance/run.sh            # needs Docker, git and Python 3
PYTHON=python tests/laravel-conformance/run.sh   # on Windows, if `python3` is the Store alias
```

1. Writes the views and data in `corpus.txt` to `build/`, and copies 17 anonymous components from [laravel.io](https://github.com/laravelio/laravel.io) (MIT licence, Copyright (c) Dries Vints) at a fixed commit. Five icon components from the `blade-icons` package are replaced by the same stub in both engines.
2. Converts every `.blade.php` with `rustblade migrate --directive title --directive shout --if-directive disk` (the custom directives below). The corpus must convert fully: a `RUSTBLADE-TODO` fails the run. So it checks the migration tool as well as the engine.
3. Renders each `cases/<name>` view with `data/<name>.json`: RustBlade through `runner/`, and Laravel (`laravel/framework` 13.45.0 in a fresh `laravel/laravel` app, cached in the Docker volume `rustblade-laravel-app`) through `render.php`. Laravel gets JSON objects as PHP objects, so `$user->name` works as on a model. Both sides are set up the same way:
   - the environment is `staging` (`$app['env']`, `Builder::environment`), for `@env`;
   - two custom directives, `@title` (sets `$title`) and `@shout` (prints), registered with `Blade::directive` and with `Builder::assign_directive`/`directive`, and a custom condition, `@disk`, registered with `Blade::if` and `Builder::if_directive`;
   - for `@can`/`@auth`, Laravel has a signed-in user and `Gate::define` rules; RustBlade gets the same answers as a `Gate` in the case's data, under `__gate`, which Laravel ignores.
4. Compares the outputs with `compare.py`. Each page is identical, equal apart from whitespace (RustBlade removes directive-only lines, D-8), equal as parsed HTML (the same tags, attribute values and text once entities are decoded), or different. The run fails on a difference that isn't listed in `KNOWN`, or when a listed difference disappears.

The known differences are decisions, documented in `docs/COMPATIBILITY.md` §4: `{{ true }}` prints `true`; `@json`/`@js` spell the same JavaScript value differently; an echo in a quoted component attribute is escaped once, where Blade escapes it twice when the prop is printed; and `format('{:.2}', x)` rounds as Rust does, halves to even, where `number_format` rounds halves up.

This run isn't part of CI, because it needs PHP, Composer and network access. Run it after changing the renderer, the component code or `rustblade migrate`, and record the result in `docs/COMPATIBILITY.md` §4a.

## Adding a case

Add to `corpus.txt` a view `=== views/cases/<name>.blade.php`, its data `=== data/<name>.json`, and any partials or components it uses. Write them in **Blade** (PHP syntax): the RustBlade version comes from `rustblade migrate`.
