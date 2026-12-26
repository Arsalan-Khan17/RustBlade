// @ts-check
import { defineConfig } from 'astro/config';
import starlight from '@astrojs/starlight';

// https://astro.build/config
export default defineConfig({
	site: 'https://rustblade.vercel.app',
	integrations: [
		starlight({
			title: 'RustBlade',
			description:
				'Blade-inspired templates for Rust. Laravel Blade syntax, Rust-native expressions, byte-for-byte Blade output — no PHP.',
			customCss: ['./src/styles/custom.css'],
			social: [
				{
					icon: 'github',
					label: 'GitHub',
					href: 'https://github.com/Arsalan-Khan17/RustBlade',
				},
			],
			editLink: {
				baseUrl:
					'https://github.com/Arsalan-Khan17/RustBlade/edit/main/site/',
			},
			lastUpdated: true,
			sidebar: [
				{
					label: 'Start here',
					items: [
						{ label: 'Introduction', slug: 'introduction' },
						{ label: 'Getting started', slug: 'getting-started' },
						{ label: 'vs Laravel Blade', slug: 'comparison' },
						{ label: 'Results & evidence', slug: 'results' },
					],
				},
				{
					label: 'Guides',
					items: [
						{ label: 'Runtime templates', slug: 'guides/runtime-templates' },
						{ label: 'Compiled templates', slug: 'guides/compiled-templates' },
						{ label: 'Components & layouts', slug: 'guides/components-and-layouts' },
						{ label: 'Framework integration', slug: 'guides/frameworks' },
						{ label: 'Migrating from Blade', slug: 'guides/migrating-from-blade' },
					],
				},
				{
					label: 'Reference',
					items: [
						{ label: 'Syntax', slug: 'reference/syntax' },
						{ label: 'Compatibility', slug: 'reference/compatibility' },
						{ label: 'Security model', slug: 'reference/security' },
					],
				},
			],
		}),
	],
});
