import { pages } from 'virtual:content';
export type { DocPage, Heading } from 'virtual:content';
export { pages };

export const pageBySlug = (slug: string) => pages.find((p) => p.slug === slug);

export interface NavGroup {
  group: string;
  pages: typeof pages;
}

export const nav: NavGroup[] = (() => {
  const groups: NavGroup[] = [];
  for (const p of pages) {
    let g = groups.find((x) => x.group === p.group);
    if (!g) {
      g = { group: p.group, pages: [] };
      groups.push(g);
    }
    g.pages.push(p);
  }
  return groups;
})();

export function siblings(slug: string) {
  const i = pages.findIndex((p) => p.slug === slug);
  return {
    prev: i > 0 ? pages[i - 1] : undefined,
    next: i >= 0 && i < pages.length - 1 ? pages[i + 1] : undefined,
  };
}
