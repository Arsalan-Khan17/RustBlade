# RustBlade documentation site

The documentation site at [rustblade.vercel.app](https://rustblade.vercel.app), built with [Astro](https://astro.build) + [Starlight](https://starlight.astro.build). Content is Markdown in `src/content/docs/`; the navigation is in `astro.config.mjs`.

## Develop

```bash
cd site
npm install
npm run dev        # http://localhost:4321
npm run build      # static output in dist/
npm run preview    # preview the built site
```

## Edit or add pages

- Pages are Markdown/MDX in `src/content/docs/`. The file's path is its URL (`guides/frameworks.md` → `/guides/frameworks/`).
- Add a page: create the `.md` file (with a `title:` frontmatter), then add it to the `sidebar` in `astro.config.mjs`.
- The sidebar, title, social links and edit-link base are all in `astro.config.mjs`.

## Deploy on Vercel

This directory is deployed as its own Vercel project:

1. In Vercel, **Import** the `Arsalan-Khan17/RustBlade` repository.
2. Set **Root Directory** to `site`.
3. Name the project **`rustblade`** so it serves at `rustblade.vercel.app`.

Vercel auto-detects Astro (build `astro build`, output `dist`). Every push to `main` then redeploys. No `vercel.json` is needed.

Keep this site in step with the repo docs (`../docs/`) and the published crate versions when they change.
