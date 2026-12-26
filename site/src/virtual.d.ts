declare module 'virtual:content' {
  export interface Heading {
    depth: number;
    id: string;
    text: string;
  }
  export interface DocPage {
    slug: string;
    title: string;
    description: string;
    group: string;
    order: number;
    html: string;
    headings: Heading[];
    text: string;
  }
  export const pages: DocPage[];
}
