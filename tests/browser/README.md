# Browser security tests

These tests check, in Chromium, Firefox and WebKit, that output RustBlade escapes can't execute. String assertions in the Rust tests can't show that, because the browser's own parsers decide what runs.

How they work:

1. `crates/rustblade/tests/browser_pages.rs` renders a set of XSS payloads into each output context: element text, double- and single-quoted attributes, `<textarea>`, `@json` and `@js` in `<script>`, `@js` in an event attribute, and `@json` in a single-quoted attribute. Two pages show documented limitations and must stay injectable: an unquoted attribute, and `@js` in a single-quoted attribute. It writes the pages and a `manifest.json`.
2. `xss.spec.js` loads every page and checks:
   - no payload ran (`window.__pwned` is unset);
   - no dialog opened and the page didn't throw;
   - the browser reads back exactly the original string.

One page is deliberately unsafe: a value in an **unquoted** attribute. HTML escaping can't make that context safe (`docs/SECURITY.md` §3), and that test asserts the injection works, so the documented warning stays true.

## Running in Docker

From the repository root:

```bash
# 1. Render the pages.
docker run --rm -v "$PWD":/work -w /work -v rustblade-pages:/pages \
  -e RUSTBLADE_BROWSER_PAGES=/pages rust:1 \
  cargo test -p rustblade --features derive --test browser_pages

# 2. Load them in the browsers.
docker run --rm -v "$PWD":/work -w /work/tests/browser -v rustblade-pages:/pages \
  -v rustblade-node-modules:/work/tests/browser/node_modules \
  -e RUSTBLADE_BROWSER_PAGES=/pages mcr.microsoft.com/playwright:v1.65.2-noble \
  bash -c "npm ci && npx playwright test"
```

The Playwright image version must match `@playwright/test` in `package.json`.

## Running locally

```bash
RUSTBLADE_BROWSER_PAGES=$PWD/target/browser-pages cargo test -p rustblade --features derive --test browser_pages
cd tests/browser && npm ci && npx playwright install --with-deps
RUSTBLADE_BROWSER_PAGES=$PWD/../../target/browser-pages npx playwright test
```
