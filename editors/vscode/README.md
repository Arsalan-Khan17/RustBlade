# RustBlade for VS Code

Syntax highlighting for [RustBlade](https://github.com/Arsalan-Khan17/RustBlade) templates, the `.blade.rs` files of both modes (runtime and compiled).

## What it highlights

- **Echoes and comments:** `{{ }}`, `{!! !!}` and `{{-- --}}`, including inside HTML attribute values and tags (`<div {{ attributes }}>`).
- **Expressions** inside echoes, directive arguments and bound component attributes: strings, numbers, `true`/`false`/`null`, operators (`??`, `?.`, `? :`, `?:`, `&&`, …), function and method calls, properties, `[ ]` and `{ }` literals, and `as`/`=>` in `@foreach`.
- **Directives:** every directive RustBlade knows, with its arguments.
  - A word character or `.` before `@` makes it text, as in RustBlade (`user@example.com`).
  - Directives RustBlade recognises but doesn't support (`@php`, `@lang`, …) are marked invalid.
  - An unknown `@name(…)` is shown as a custom directive, for directives your application registers. One without arguments isn't highlighted, because the grammar can't know which names you register.
- **Escapes:** `@@if`, `@{{ … }}` and `@{!! … !!}` are text, and so is everything between `@verbatim` and `@endverbatim` (still highlighted as HTML).
- **Components:** `<x-name>`, `</x-name>`, `<x-slot:name>`, and bound attributes (`:user="user"`), whose values are highlighted as expressions; `::attr` is passed through as text.
- **HTML, CSS and JavaScript:** everything else is VS Code's own HTML grammar.

`.blade.rs` files open as RustBlade rather than Rust, because VS Code picks the language with the longest matching extension.

## Install

The extension isn't on the Marketplace yet. Build it and install the file:

```sh
cd editors/vscode
npm ci
npx vsce package                       # writes rustblade-<version>.vsix
code --install-extension rustblade-*.vsix
```

CI also builds the `.vsix` on every push, as the `rustblade-vscode` artifact of the CI workflow.

For Emmet in templates, add to your settings:

```json
"emmet.includeLanguages": { "rustblade": "html" }
```

## Development

```sh
npm ci
npm test
```

`npm test`:
1. checks that the grammar's directive names match `crates/rustblade-core/src/directives.rs` (`scripts/check-directives.mjs`);
2. checks that `test/readme/` holds every RustBlade example in the repository's README (`scripts/readme-examples.mjs --check`);
3. downloads VS Code's HTML grammar at a pinned commit, checking its SHA-256 (`scripts/fetch-html-grammar.mjs`);
4. runs the unit tests in `test/unit/`, which assert the scopes of each construct;
5. compares the README examples' tokens with the snapshots in `test/readme/`.

The tests use [vscode-tmgrammar-test](https://github.com/PanAeon/vscode-tmgrammar-test), which tokenises with `vscode-textmate`, VS Code's own engine. VS Code's CSS and JavaScript grammars aren't loaded in tests, so the tool reports them as not found. That doesn't affect the result.

After changing the README or the grammar:

```sh
node scripts/readme-examples.mjs
npx vscode-tmgrammar-snap --updateSnapshot -s text.html.rustblade -g test/grammars/html.tmLanguage.json "test/readme/*.blade.rs"
```

Then review the snapshot diff before committing it.

## License

MIT or Apache-2.0, at your option, as RustBlade.
