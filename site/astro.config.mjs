// The documentation site: README.md and docs/*.md, copied into the content
// collection by scripts/sync-docs.mjs before every build, behind a front page
// of its own (src/pages/index.astro), and published on GitHub Pages by
// .github/workflows/docs.yml.

import starlight from '@astrojs/starlight'
import { defineConfig } from 'astro/config'

import { sidebar } from './sidebar.mjs'
import { base, repository, site } from './site.mjs'

export default defineConfig({
  site,
  base,
  integrations: [
    starlight({
      title: 'arr-metadata-server',
      description:
        'A self-hosted metadata server for Sonarr, Radarr, Plex and the TMDB, TheTVDB and AniList clients.',
      social: [{ icon: 'github', label: 'GitHub', href: repository }],
      sidebar,
      customCss: ['./src/styles/theme.css'],
      // One page has a hero, the front page, and it is this one.
      components: { Hero: './src/components/Opening.astro' },
    }),
  ],
})
