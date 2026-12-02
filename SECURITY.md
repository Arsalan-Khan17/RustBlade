# Security Policy

## Supported versions

RustBlade is in early development (0.x) and has not been released yet. Security fixes go to the `main` branch; once 0.1 is published, the latest 0.x release will receive them.

## Reporting a vulnerability

Please **do not** open a public issue for a security problem.

> **Pending: the project owner must supply the private reporting channel before the first release.** Until then, use GitHub's private vulnerability reporting ("Report a vulnerability" on the repository's Security tab) if the owner has enabled it, or contact the repository owner privately through GitHub.

Please include:

- the affected crate and version (or commit);
- a minimal template and context that reproduce the problem;
- what you expected and what happened, such as unescaped output or a panic.

## Scope

The threat model, the controls and the tests behind them are in [docs/SECURITY.md](docs/SECURITY.md). In short:

- Template authors are trusted; data passed to templates is not.
- Rendering templates written by end users (for example, in a CMS) is **not** a supported use case in 0.x.
- HTML escaping doesn't make unquoted attributes, `<script>` or `<style>` bodies, or `javascript:` URLs safe. `docs/SECURITY.md` §3 explains what to do instead.

Reports in any of these areas are in scope:
- escaping bypasses in supported contexts;
- view names that escape their template root;
- panics, stack overflows or unbounded resource use from template input or data;
- the migration tool writing outside the directory it was given.
