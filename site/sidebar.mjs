// The site's pages, in the order they are read: the sidebar's groups, which
// the front page lists as well, there being no sidebar on it.

/** A page of the sidebar: its file under docs/, and a label shorter than its title. */
const page = (slug, label) => ({ slug, label })

export const sidebar = [
  {
    label: 'Getting started',
    items: [
      page('overview', 'Overview'),
      page('features', 'What it does'),
      page('install', 'Installing and running'),
      page('configuration', 'Configuration'),
    ],
  },
  {
    label: 'Clients',
    items: [
      page('integration', 'Pointing your stack here'),
      page('sonarr-radarr', 'Sonarr and Radarr'),
      page('plex', 'Plex'),
      page('relays', 'The relays'),
    ],
  },
  {
    label: 'The catalogue',
    items: [
      page('sources', 'Where the data comes from'),
      page('languages', 'Languages'),
      page('notifications', 'Notifications'),
      page('exports', 'Exports'),
      page('editing', 'Editing'),
      page('data', 'Data'),
      page('interface', 'The interface'),
      page('media', 'Keeping the media'),
    ],
  },
  {
    label: 'Running it',
    items: [
      page('access', 'Accounts and access'),
      page('security', 'What is closed, and how'),
      page('reverse-proxy', 'Behind a reverse proxy'),
      page('caching', 'Caching'),
      page('instances', 'Several instances'),
      page('cli', 'The command line'),
    ],
  },
  {
    label: 'Reference',
    items: [page('settings', 'Settings'), page('api', 'The API')],
  },
]
