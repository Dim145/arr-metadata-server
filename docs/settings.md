# Settings reference

<!-- Written by `UPDATE_DOCS=1 cargo test settings_reference`, from src/settings/registry.rs
     and src/settings/reference.rs: change those, then run it, rather than editing this page. -->

A setting is how the server behaves: stored in its database, changed from the administration
without a restart, and recorded in the audit trail as `setting.changed` when it is. How the
server is deployed — its addresses, its keys, its database — is told by environment variables
instead: see [Configuration](configuration.md).

Each setting says what it holds, what it begins as, and where it may be set:

- **server**: for every caller;
- **client**: for one API key, over the server's value;
- **peer**: for one rule of the list of allowed addresses — which is how a client that sends no
  key, Sonarr or Radarr, is known — over the server's value and the key's.

The narrowest scope that sets a value wins. A setting is set for a key or a rule from that key's
or that rule's own settings, on **Keys & network**.

The default is what a server begins with when its environment names none of the variables
below. Where a variable is named, it gives the setting its first value instead: at the first
start, or at the first start of the version that added the setting. From then on the variable
is not read again, and the setting is changed in the interface. **Settings** marks a setting
changed from what it began as, and takes it back in one press.

Through the API, as an administrator: `GET /api/v1/settings/registry` lists every setting and
what it may hold; `GET /api/v1/settings/{scope}/{id}` says what applies at a scope — `server`
and `-`, `client` and a key's id, `peer` and a rule's id — and, at the server's, what each
value began as, `default`; `PUT` there with `{"key": …, "value": …}` sets one, and
`"value": null` stops setting it at that scope; `DELETE` there clears everything a key or a
rule set. The settings of signing in (`oidc.*`, `auth.*`) and of Sonarr's and Radarr's
connections (`arr.*`) are written through the pages that check them as a whole, and the
settings endpoint refuses them.

## Answering

On **Settings › Answering**: the language and the country answers are given for, and how
much they carry.

| Setting | Holds | Default | Set at |
| --- | --- | --- | --- |
| [`tmdb.language`](#tmdblanguage) | text | `en-US` | server, client, peer |
| [`tmdb.watchRegion`](#tmdbwatchregion) | text | `US` | server, client, peer |
| [`tmdb.searchLimit`](#tmdbsearchlimit) | a whole number, `1` to `50` | `10` | server |
| [`tmdb.castLimit`](#tmdbcastlimit) | a whole number, `1` to `200` | `25` | server |
| [`tmdb.crewLimit`](#tmdbcrewlimit) | a whole number, `0` to `500` | `30` | server |
| [`tmdb.imageLimit`](#tmdbimagelimit) | a whole number, `1` to `50` | `5` | server |

### `tmdb.language`

The language works are stored in and answered in, as a TMDB tag: `en-US`, `fr-FR`. Set for a
key or an address rule, it is the language that caller is answered in instead; a language
not held yet is fetched the first time it is asked for, and kept. Sonarr v4 always asks in
English and Radarr names no language at all, so this is how either is answered in another:
see [Languages](languages.md).

`AMS_TMDB_LANGUAGE` gives it its first value.

### `tmdb.watchRegion`

The country whose streaming, rental and purchase services a work's page lists, as an ISO
3166-1 alpha-2 code: `FR`, `US`. Like the language, it can be set for a key or an address
rule. Left at its first value, it gives way on the site to the country of the language a
reader has chosen, where that language names one: see [Release dates and certifications by
country](data.md#release-dates-and-certifications-by-country).

Its first value is the country of the starting language's tag — `fr-FR` gives `FR` — or `US`
when the tag names none.

### `tmdb.searchLimit`

How many works a search hands back.

`AMS_TMDB_SEARCH_LIMIT` gives it its first value.

### `tmdb.castLimit`

How many of TMDB's actors a work keeps, top of the bill first. Each is a row, and a portrait
to fetch and keep; a work already held takes a new figure at its next refresh.

### `tmdb.crewLimit`

How many of TMDB's crew a work keeps, every department — directing, writing, production,
music, camera, editing and the rest — the most telling jobs first. `0` keeps none; a work
already held takes a new figure at its next refresh.

### `tmdb.imageLimit`

How many of TMDB's posters and backdrops a work keeps, the best of each language first;
keyart and logos take three fifths of it, rounded up — so `5` keeps five posters, five
backdrops, three keyart and three logos. A work already held takes a new figure at its next
refresh.

## Other metadata services

On **Settings › Other metadata services**: Sonarr's and Radarr's own metadata services, and
TheTVDB's search, beside TMDB. *Enrichment* asks a service on every fetch and merges what it
says; a *fallback* asks it only when nothing else could answer, so with enrichment on, the
fallback never fires. See [Where the data comes from](sources.md).

| Setting | Holds | Default | Set at |
| --- | --- | --- | --- |
| [`tvdb.searchFallback`](#tvdbsearchfallback) | `true` or `false` | `true` | server |
| [`tvdb.castLimit`](#tvdbcastlimit) | a whole number, `1` to `200` | unset | server |
| [`skyhook.fallback`](#skyhookfallback) | `true` or `false` | `true` | server |
| [`skyhook.enrich`](#skyhookenrich) | `true` or `false` | `true` | server |
| [`radarr.fallback`](#radarrfallback) | `true` or `false` | `true` | server |
| [`radarr.enrich`](#radarrenrich) | `true` or `false` | `true` | server |
| [`sonarr.sceneMappings`](#sonarrscenemappings) | `true` or `false` | `false` | server |
| [`sonarr.sceneMappingSearch`](#sonarrscenemappingsearch) | `true` or `false` | `true` | server |

### `tvdb.searchFallback`

Search TheTVDB when what is stored and TMDB both found nothing: TheTVDB knows series TMDB
has never heard of.

`AMS_TVDB_ENABLED` gives it its first value.

### `tvdb.castLimit`

How many of TheTVDB's characters a series keeps, in TheTVDB's order: each is matched to the
person of the cast another source gave — by name, whatever its accents and the order of its
words — or added after it, and gives the person TheTVDB's id. A work already held takes a
new figure at its next refresh. Unset, it is `25`.

### `skyhook.fallback`

Ask Skyhook, Sonarr's own metadata service, only when nothing else could answer: for a
series no other source gave, and for a search TheTVDB found nothing for either.

`AMS_SKYHOOK_FALLBACK` gives it its first value.

### `skyhook.enrich`

Ask Skyhook on every fetch of a series as well, and merge what it says into TheTVDB's: one
call more per refresh, and `skyhook.fallback` never fires.

`AMS_SKYHOOK_ENRICH` gives it its first value.

### `radarr.fallback`

Ask Radarr's own metadata service, `api.radarr.video`, only when nothing else could answer
for a film.

`AMS_RADARR_METADATA_FALLBACK` gives it its first value.

### `radarr.enrich`

Ask Radarr's service on every fetch of a film as well, and merge what it says into TMDB's:
one call more per refresh, and `radarr.fallback` never fires.

`AMS_RADARR_METADATA_ENRICH` gives it its first value.

### `sonarr.sceneMappings`

Hand Sonarr's list of alternate titles on with this catalogue's titles added — in the
language of the answers, in English, and romanised from the work's own, the ones Sonarr can
match without mistaking one series for another — so that a release named in one of them is
recognised. It needs `services.sonarr.tv` resolved to this server; off, the list is handed
on as it is. See [Sonarr's alternate titles](integration.md#sonarrs-alternate-titles).

`AMS_SONARR_SCENE_MAPPINGS` gives it its first value.

### `sonarr.sceneMappingSearch`

Have Sonarr search with a series' title in the language of the answers too: one query more
per search, on an indexer that cannot be searched by id. The other titles added serve only
to recognise releases.

`AMS_SONARR_SCENE_MAPPING_SEARCH` gives it its first value.

## Further sources

On **Settings › Further sources**: sources beyond the four the server starts with, each off
until switched on, none needing a key — Plex's theme library aside, which is asked with a
Plex account token. See [Further sources](sources.md#further-sources).

| Setting | Holds | Default | Set at |
| --- | --- | --- | --- |
| [`tvmaze.enabled`](#tvmazeenabled) | `true` or `false` | `false` | server |
| [`anilist.enabled`](#anilistenabled) | `true` or `false` | `false` | server |
| [`mal.enabled`](#malenabled) | `true` or `false` | `false` | server |
| [`mal.fallback`](#malfallback) | `true` or `false` | `true` | server |
| [`imdb.enabled`](#imdbenabled) | `true` or `false` | `false` | server |
| [`imdb.akas`](#imdbakas) | `true` or `false` | `false` | server |
| [`imdb.episodes`](#imdbepisodes) | `true` or `false` | `false` | server |
| [`tvmaze.index`](#tvmazeindex) | `true` or `false` | `false` | server |
| [`wikidata.enabled`](#wikidataenabled) | `true` or `false` | `false` | server |
| [`imdb.regions`](#imdbregions) | text | unset | server, client, peer |
| [`fankai.enabled`](#fankaienabled) | `true` or `false` | `false` | server |
| [`fankai.wiki`](#fankaiwiki) | `true` or `false` | `false` | server |
| [`animethemes.enabled`](#animethemesenabled) | `true` or `false` | `false` | server |
| [`plex.themes`](#plexthemes) | `true` or `false` | `false` | server |

### `tvmaze.enabled`

TVmaze, for the moment each episode aired, wherever its date agrees with TheTVDB's — so an
episode moved to another slot reaches Sonarr on time. Never used for numbering. Its data is
CC BY-SA, credited on every page.

`AMS_TVMAZE_ENABLED` gives it its first value.

### `anilist.enabled`

AniList, for anime: its score, and the romaji and native titles Radarr matches anime film
releases against. While it or MyAnimeList is on, the anime identifier list is kept
downloaded, which also lets Sonarr's AniList and MyAnimeList import lists find series nobody
has added yet.

`AMS_ANILIST_ENABLED` gives it its first value.

### `mal.enabled`

MyAnimeList, for anime: its score and its titles — through its own API when
`AMS_MAL_CLIENT_ID` is set, through Tenrai otherwise, a mirror written to Jikan's schema
that needs no key. Uses the same identifier list as AniList.

`AMS_MAL_ENABLED` gives it its first value.

### `mal.fallback`

When the way into MyAnimeList that was asked does not answer — no connection, an error of
its own, a rate limit that outlasts the wait — ask the next: Tenrai after the official API,
then Jikan, an instance of one's own (`AMS_JIKAN_UPSTREAM`; the public service closed on
2026-10-01). One that did not answer is passed over for five minutes; a 404 is an answer,
and asks no other. Off, only the first is asked.

### `imdb.enabled`

IMDb's own ratings, downloaded daily for the works held here; IMDb's rating is also the one
Sonarr is given, as Skyhook does. For personal, non-commercial use only.

`AMS_IMDB_ENABLED` gives it its first value.

### `imdb.akas`

IMDb's titles by region (`title.akas`), read through weekly — half a gigabyte, of which only
the works held here are kept — so that Radarr is given a film's titles in the regions of
`imdb.regions` among its alternative titles. Nothing else is given them: to Sonarr, each
would be one more search. For personal, non-commercial use only.

### `imdb.episodes`

IMDb's episodes (`title.episode`), read through weekly — fifty megabytes, of which only the
series held here are kept — so that an episode IMDb numbers as the official order does
carries IMDb's id in its `.nfo` document and on its page, with IMDb's rating of it there
while `imdb.enabled` is on. Matched by its numbers, the page says the match is the less sure
for it.

### `tvmaze.index`

TVmaze's index of every series it lists, read through weekly — a few hundred pages the first
time, the series changed since after — and kept whole: Sonarr's search still finds a series,
under its TheTVDB id, when the providers do not answer, and its weight goes into the
popularity worked out here for a work TMDB gives none. Its data is CC BY-SA, credited on
every page. See [TVmaze's index](sources.md#tvmazes-index).

### `wikidata.enabled`

Wikidata's links between the sites' ids — IMDb, TMDB, TheTVDB, TVmaze, AniList, MyAnimeList,
AniDB — read through weekly by one query for each of eight sites, TMDB's and TheTVDB's films
and series counted apart, and kept in the database: an id a client asks by leads to the work
held here under another of its ids, and to the ids TMDB and TheTVDB are asked by where TMDB
does not answer or does not know the work. It never changes the id a client holds a work by.
The links read before stay until a reading completes. Wikidata's data is CC0. See
[Wikidata's links](sources.md#wikidatas-links).

### `imdb.regions`

The regions whose titles Radarr is given while `imdb.akas` is on: two-letter codes,
`FR, BE, CA`, or IMDb's own — `XWW` is the world, in English. Set for a key or an address
rule, it is that Radarr's own. Unset, the country of the language a Radarr is answered in:
`fr-FR` gives it the French titles, and a language that names no country the United States'.

### `fankai.enabled`

The Fan-Kai productions, from Fankai's own metadata service: each recut anime as a series,
its sagas as seasons and its films as episodes, numbered the way Fankai names its files.
Fetched only when asked for; switched off, what was fetched stays as it is.

`AMS_FANKAI_ENABLED` gives it its first value.

### `fankai.wiki`

Each Fan-Kai's page on the Fankai community's wiki: the AniList and MyAnimeList entries it
was cut from, and the Fan-Kai that follows it. One call per Fan-Kai fetch, and only while
`fankai.enabled` is on. Its content is CC BY-SA, credited on every page.

`AMS_FANKAI_WIKI_ENABLED` gives it its first value.

### `animethemes.enabled`

The theme music of the anime series, from AnimeThemes: the opening each began with, found by
the MyAnimeList or AniList entry of its first season. One call per fetch of an anime, and
the sound itself, a few megabytes, once, where the media store keeps the themes. A series
that is no anime has none there.

`AMS_ANIMETHEMES_ENABLED` gives it its first value.

### `plex.themes`

The theme music of the series, from Plex's theme library: thirty seconds of MP3, for about
six series in ten, asked of Plex's own service — never of a Plex Media Server — with the
Plex account token `AMS_PLEX_TOKEN` holds, which goes nowhere else. It needs that token, and
a media store that keeps the themes (`media.store`, `media.audio`): the address Plex gives
is signed and expires, so the sound is fetched once and kept. One lookup per series,
remembered thirty days. A theme given by hand, by Fankai or by AnimeThemes comes first, and
a film has none. See [Plex's theme library](sources.md#plexs-theme-library).

`AMS_PLEX_THEMES_ENABLED` gives it its first value.

## Order of the sources

Put in order on the **Sources** page, where the providers are the columns.

| Setting | Holds | Default | Set at |
| --- | --- | --- | --- |
| [`sources.priority`](#sourcespriority) | text | `tmdb,tvdb,skyhook,radarr,fanart,tvmaze,anilist,mal,fankai,fankaiwiki,animethemes,plex` | server |

### `sources.priority`

The order the merge takes the providers in, most trusted first: their names, separated by
commas, each at most once. A provider left out comes after the rest. A work takes a new
order at its next refresh. See [Where the data comes from](sources.md).

`AMS_PROVIDER_PRIORITY` gives it its first value.

## Numbering

On **Settings › Everything else**. See [Who numbers a
series](sonarr-radarr.md#who-numbers-a-series).

| Setting | Holds | Default | Set at |
| --- | --- | --- | --- |
| [`numbering.fallbackAfter`](#numberingfallbackafter) | a whole number, `0` to `30` | unset | server |

### `numbering.fallbackAfter`

How many refreshes in a row TheTVDB may leave a series unanswered — counted twenty hours
apart at the least, so that an outage of an afternoon counts once — before TMDB numbers the
series in its place: TMDB's seasons and episodes, or its group of the original air date
where that one numbers the same episodes and puts more of them where TheTVDB had them, each
keeping the TheTVDB id it had. The audit trail says so (`item.numbering_fallback`), the
notifications that want it are told (`numbering.fallback`), and the work's page and its
editor carry a banner with the way back. TheTVDB takes its numbering back of itself when it
answers again, unless an order of the series was frozen as its aired numbering meanwhile. A
series TheTVDB no longer knows — it answers that it has no such series at two refreshes in a
row, twenty hours apart at the least, or its feed of updates says it deleted the series or
merged it into another — is numbered as it was served then, frozen, the episodes that air
afterwards placed after it; see [A series TheTVDB no longer
knows](sonarr-radarr.md#a-series-thetvdb-no-longer-knows). `0`: never, neither. Unset, it is
`3`.

## Journal

On **Settings › Everything else**. See [The journal](editing.md#the-journal).

| Setting | Holds | Default | Set at |
| --- | --- | --- | --- |
| [`history.keepDays`](#historykeepdays) | a whole number, `0` to `3650` | unset | server |

### `history.keepDays`

How many days each work's journal keeps a change — a value a source gave or took, a lock
set, changed or lifted — before the pass that prunes the audit trail takes it away; `0`
keeps every one. A change taken away can no longer be gone back to from the journal, and a
lock its source moved under before then is no longer counted among those the dashboard
names. Unset, it is `365`.

## Merges

On **Settings › Everything else**. See [Duplicates](editing.md#duplicates).

| Setting | Holds | Default | Set at |
| --- | --- | --- | --- |
| [`merge.undoDays`](#mergeundodays) | a whole number, `0` to `365` | unset | server |

### `merge.undoDays`

For how many days a merge of two works can be undone from the survivor's editor, or with
`POST /api/v1/items/{id}/unmerge`: the merged work comes back as a work of its own, what
moved onto the survivor and is still as the merge left it goes back, and the names it was
known by stop answering with the survivor. Past it, the merge stands, and the API answers
`410 Gone`; the names stay the survivor's for good. `0`: no merge can be undone. Read when
an undo is asked for, so a longer window reaches the merges already made. Unset, it is `14`.

## Automatic refresh

On **Settings › Automatic refresh**: stored works are fetched again as what is known about
them ages.

| Setting | Holds | Default | Set at |
| --- | --- | --- | --- |
| [`refresh.enabled`](#refreshenabled) | `true` or `false` | `true` | server |
| [`refresh.intervalSeconds`](#refreshintervalseconds) | a whole number, `60` to `604800` | `900` | server |
| [`refresh.batchSize`](#refreshbatchsize) | a whole number, `1` to `500` | `25` | server |
| [`refresh.ttlContinuing`](#refreshttlcontinuing) | a whole number, `60` to `31536000` | `21600` | server |
| [`refresh.ttlEnded`](#refreshttlended) | a whole number, `60` to `315360000` | `604800` | server |

### `refresh.enabled`

Fetch stored works again on a schedule. Off, nothing is fetched on the schedule's account;
the housekeeping that runs beside it goes on.

`AMS_REFRESH_ENABLED` gives it its first value.

### `refresh.intervalSeconds`

How long the scheduler waits between two sweeps, in seconds.

`AMS_REFRESH_INTERVAL` gives it its first value.

### `refresh.batchSize`

How many works one sweep fetches again.

`AMS_REFRESH_BATCH_SIZE` gives it its first value.

### `refresh.ttlContinuing`

How long a work still changing — a series still airing, a film not out yet — keeps before it
is fetched again, in seconds: `21600` is six hours. An episode about to air brings it back
sooner. A work takes a change at its next refresh. TMDB's terms of use allow what it
answered to be kept six months at the most, so past `15552000` — a hundred and eighty days —
a work whose last refresh is older than that is asked of TMDB again anyway, every six
months, by a light refresh: TMDB alone, the other sources keeping what they last gave, taken
by the sweep after the works that are due.

`AMS_REFRESH_CONTINUING_TTL` gives it its first value.

### `refresh.ttlEnded`

The same for a work done changing — an ended series, a released film: `604800` is a week,
and ten years is the most. The six months TMDB allows hold here too: past `15552000`, the
sweep asks TMDB again every six months and keeps the rest as it is.

`AMS_REFRESH_ENDED_TTL` gives it its first value.

## Adult titles

On **Settings › Adult titles**, and `adult.clientPolicy` on a key's or an address rule's own
settings. Off unless somebody turns them on; [Adult titles](access.md#adult-titles) says in
which order the answers are taken.

| Setting | Holds | Default | Set at |
| --- | --- | --- | --- |
| [`adult.mode`](#adultmode) | `hidden` or `visible` | `hidden` | server |
| [`adult.clientPolicy`](#adultclientpolicy) | `inherit`, `allow` or `deny` | unset | client, peer |
| [`adult.force`](#adultforce) | `true` or `false` | `false` | server, client, peer |

### `adult.mode`

`hidden`: nobody is served an adult title, whatever any client asks for. `visible`: one is
served to a request that asks for it, within what its client's own policy allows.

`AMS_TMDB_INCLUDE_ADULT=true` makes its first value `visible`.

### `adult.clientPolicy`

What one client is served, within what the server allows: `allow` and `deny` decide for that
key or that address rule alone, and `inherit` follows the server. Unset, it inherits.

### `adult.force`

Discard the client's own `include_adult` and use this server's answer instead, both towards
the providers and when filtering what goes back.

## Opening and APIs

On **Opening & APIs**: who may come in, and through which door. An API switched off answers
`503` with the code `surface_disabled`, which Sonarr and Radarr read as "try again later".
See [Accounts and access](access.md).

| Setting | Holds | Default | Set at |
| --- | --- | --- | --- |
| [`site.access`](#siteaccess) | `private` or `public` | `private` | server |
| [`registration.mode`](#registrationmode) | `closed`, `invite`, `approval` or `open` | `closed` | server |
| [`registration.role`](#registrationrole) | `member` or `editor` | `member` | server |
| [`keys.maxPerUser`](#keysmaxperuser) | a whole number, `0` to `50` | `5` | server |
| [`api.sonarr`](#apisonarr) | `true` or `false` | `true` | server |
| [`api.radarr`](#apiradarr) | `true` or `false` | `true` | server |
| [`api.plex`](#apiplex) | `true` or `false` | `true` | server |
| [`api.tmdb`](#apitmdb) | `true` or `false` | `true` | server |
| [`api.tvdb`](#apitvdb) | `true` or `false` | `true` | server |
| [`api.anilist`](#apianilist) | `true` or `false` | `true` | server |
| [`api.native`](#apinative) | `true` or `false` | `true` | server |
| [`mcp.enabled`](#mcpenabled) | `true` or `false` | `false` | server |
| [`mcp.write`](#mcpwrite) | `true` or `false` | `false` | server |
| [`api.tmdbMembers`](#apitmdbmembers) | `true` or `false` | `false` | server |
| [`tmdb.relayCredential`](#tmdbrelaycredential) | `server` or `client` | `server` | server |
| [`tvdb.relayCredential`](#tvdbrelaycredential) | `server` or `client` | `server` | server |
| [`relays.staleIfError`](#relaysstaleiferror) | `true` or `false` | `true` | server |
| [`tmdb.images`](#tmdbimages) | `tmdb` or `server` | `tmdb` | server |
| [`tmdb.relayMode`](#tmdbrelaymode) | `relay`, `local-first` or `local-only` | `relay` | server |
| [`tvdb.relayMode`](#tvdbrelaymode) | `relay`, `local-first` or `local-only` | `relay` | server |
| [`anilist.relayMode`](#anilistrelaymode) | `relay`, `local-first` or `local-only` | `relay` | server |

### `site.access`

Whether the catalogue can be read without signing in. `public` opens its reading pages to
anyone — the works, the schedule, a person's credits, the feeds; `private` sends every page
to the sign-in page. The APIs ask for their credential either way, and administration is
never open. `AMS_PUBLIC_BROWSE=false` keeps the site private whatever this says.

`AMS_PUBLIC_BROWSE=true` makes its first value `public`.

### `registration.mode`

Who may open an account: `closed`, only an administrator; `invite`, whoever holds a code
made on the Members page; `approval`, anybody, who then waits for an administrator; `open`,
anybody. An open door only ever opens a member's account.

### `registration.role`

The role an account that signed up for approval is given once it is approved: `member` or
`editor`, never an administrator.

### `keys.maxPerUser`

How many API keys a member or an editor may make for themselves. At 1, each has their own
key and regenerates it; at 0, only administrators make keys. Administrators, and the
server's own keys, are not counted.

### `api.sonarr`

Sonarr's API: Skyhook's editions, `/v1/tvdb/…`, `/v2/tvdb/…` and `/v2/tmdb/…`, and the
alternate-title list of `services.sonarr.tv`, `/v1/scenemapping`.

### `api.radarr`

Radarr's API, in `api.radarr.video`'s place: `/v1/movie/…`, `/v1/search` and `/v1/list/…`.

### `api.plex`

The metadata provider Plex Media Server is given by its address, `/plex`. See
[Plex](plex.md).

### `api.tmdb`

The TMDB relay, `/3/…` and `/4/…`.

### `api.tvdb`

The TheTVDB relay, `/v4/…`.

### `api.anilist`

The AniList relay, `graphql.anilist.co` on the clients' door.

### `api.native`

The native API, `/api/v1/…`, called with a key. The interface's own session is never turned
away, whatever this says: switching it off cannot lock out the person who did.

### `mcp.enabled`

The MCP server, `/mcp`, which agents such as Claude Code and Open WebUI call: tools that
read the catalogue. Off, it answers `503` with the code `mcp_disabled`. It takes a key with
the `mcp` scope, in a header; switched on **Keys & network**, and under **Settings ›
Everything else**. On, agents — large language models — read TMDB's data with the rest,
which TMDB's API terms forbid in connection with an AI application (§1.C) and count as
commercial use in an LLM chatbot (§2.A); the start says so in the log. See [The
API](api.md#connecting-claude-code-or-open-webui).

### `mcp.write`

The MCP server's tools that write, for a key with the `mcp:write` scope: bring a work in,
refresh one, correct a field and lock it, switch a work on or off, change a hand-made list,
run a background task. Off, every agent only reads, whatever its key. What a person locked
or entered by hand is never an agent's to change. Switched on **Keys & network**; needs
`mcp.enabled`. See [The API](api.md#letting-an-agent-write).

### `api.tmdbMembers`

Let members — in person, or with their keys — use the relays: TMDB's, TheTVDB's and
AniList's, which spend the operator's quotas. Editors and administrators may whenever a
relay is on.

### `tmdb.relayCredential`

Whose key the TMDB relay asks TMDB with: `server`, this server's (`AMS_TMDB_API_KEY`), in
place of whatever the client sent; `client`, the client's own, handed on as it came — a key
issued here is then refused, and the list of allowed addresses guards the relay. See [Whose
key the service is asked with](relays.md#whose-key-the-service-is-asked-with).

### `tvdb.relayCredential`

The same for the TheTVDB relay: `server` asks TheTVDB with this server's key
(`AMS_TVDB_API_KEY`); `client` has every client sign in with its own TheTVDB key, and
refuses a key issued here.

### `relays.staleIfError`

When TMDB, TheTVDB or AniList fails — no answer in time, too many requests, a `500`, `502`,
`503` or `504`, and AniList's `403` when its API is off — answer with what the relay kept of
the same request, its age in an `Age` header: the last good answer, up to a week old for
TMDB and TheTVDB and a day for AniList; else, for TMDB's and TheTVDB's reference lists — the
configuration, the genres, the certifications, the languages, the types and statuses — the
copy kept in the database, up to 180 days old. Only what was asked with this server's own
keys is kept, and a lock is written into a stale answer as into any other. Off, the
service's failure is handed on as it came. See [The relays](relays.md).

### `tmdb.images`

Where the TMDB relay sends its clients for pictures, through `/3/configuration`: `tmdb`,
TMDB's own image server; `server`, this server, from the media it keeps — which takes a
media store (`AMS_MEDIA_STORAGE`) and `AMS_PUBLIC_URL`. Without either, `server` does what
`tmdb` does.

### `tmdb.relayMode`

How the TMDB relay answers: `relay` asks TMDB for everything and writes the locks into its
answers; `local-first` answers a work this server holds — a film, a series, its seasons and
episodes, a `find` by one of its ids, a collection one of whose films it holds — itself, in
TMDB's shape, from the catalogue, corrections and works entered by hand included, puts the
catalogue's works first in searches, and asks TMDB for the rest; `local-only` never asks
TMDB: it answers the same works the same way, TMDB's own "not found" for a work held nowhere
here, the catalogue's works alone in a search or a list, a reference list as it was last
kept, as this server writes it, or empty, and refuses what belongs to an account. See
[Running offline](relays.md#running-offline).

### `tvdb.relayMode`

How the TheTVDB relay answers: `relay` asks TheTVDB for everything and writes the locks into
its answers; `local-first` answers a series or a film this server holds — its record and its
characters, its episodes in any order, its seasons and episodes, one of its characters asked
alone — itself, in TheTVDB's shape, from the catalogue, puts the catalogue's works first in
searches, and asks TheTVDB for the rest; `local-only` never asks TheTVDB, not even to sign
in: it answers the same works the same way, TheTVDB's own "not found" for what is held
nowhere here, the catalogue's works alone in a search, a reference list as it was last kept,
as this server writes it, or empty, and refuses what belongs to a user. See [Running
offline](relays.md#running-offline).

### `anilist.relayMode`

How the AniList relay answers: `relay` asks AniList for everything and writes the locks into
its answers; `local-first` answers a query about the entries this server holds itself, in
AniList's shape — an entry by AniList's or MyAnimeList's id, a work or one of its seasons or
cours, a page of such entries named by their ids and their schedules, AniList's genres — and
asks AniList for the rest: searches, pages of its catalogue, anything of an account or of
somebody, and anything only AniList can say; `local-only` never asks AniList: it answers the
same queries the same way, AniList's own "Not Found." for an entry held nowhere here, the
entries held here alone in a search or a page, and refuses a mutation and anything of an
account; a token of somebody's own goes nowhere. See [AniList's
clients](relays.md#anilists-clients) and [Running offline](relays.md#running-offline).

## Signing in through an identity provider

On **Opening & APIs**, and written together through `PUT /api/v1/admin/oidc`, where they are
checked as a whole. The provider is offered once `oidc.enabled` is on and the issuer, the
client ID and `AMS_PUBLIC_URL` are set. See [Signing in through an identity
provider](access.md#signing-in-through-an-identity-provider).

| Setting | Holds | Default | Set at |
| --- | --- | --- | --- |
| [`oidc.enabled`](#oidcenabled) | `true` or `false` | `false` | server |
| [`oidc.issuer`](#oidcissuer) | text, or nothing | unset | server |
| [`oidc.clientId`](#oidcclientid) | text, or nothing | unset | server |
| [`oidc.clientSecret`](#oidcclientsecret) | a secret, never read back | unset | server |
| [`oidc.scopes`](#oidcscopes) | text | `openid profile email` | server |
| [`oidc.buttonLabel`](#oidcbuttonlabel) | text, or nothing | unset | server |
| [`oidc.autoRegister`](#oidcautoregister) | `true` or `false` | `false` | server |
| [`oidc.roleClaim`](#oidcroleclaim) | text, or nothing | unset | server |
| [`oidc.adminValues`](#oidcadminvalues) | text, or nothing | unset | server |
| [`oidc.editorValues`](#oidceditorvalues) | text, or nothing | unset | server |
| [`auth.passwordLogin`](#authpasswordlogin) | `true` or `false` | `true` | server |

### `oidc.enabled`

Offer signing in through the identity provider.

### `oidc.issuer`

The provider's issuer URL, which its discovery document is read from. HTTPS, unless it is a
local address.

### `oidc.clientId`

The client ID registered at the provider.

### `oidc.clientSecret`

The client's secret. `AMS_OIDC_CLIENT_SECRET` wins over it when it is set, and keeps it out
of the database.

### `oidc.scopes`

The scopes asked for, separated by spaces; `openid` is always asked for.

### `oidc.buttonLabel`

What the sign-in page's button says. Empty, *Continue with the identity provider*.

### `oidc.autoRegister`

Open an account for someone the provider vouches for and who has none here yet: a member's,
unless the role claim says more — and waiting for approval when sign-ups do. Off, only an
account already tied to the provider signs in through it.

### `oidc.roleClaim`

The claim roles are read from: `groups`, or a path such as `realm_access.roles`. Named, the
provider decides the role at every sign-in, but never takes away the last administrator.

### `oidc.adminValues`

The values of the role claim that make an administrator, separated by commas.

### `oidc.editorValues`

The values of the role claim that make an editor, separated by commas.

### `auth.passwordLogin`

Offer the password form. It can be switched off only once the provider answers its discovery
test and somebody could still be let back in. Off, only the provider signs people in —
except the account `AMS_ADMIN_USERNAME` names, which keeps its password for the day the
provider is down — and sign-ups by password close with it. It counts as on while no provider
is set up, and `AMS_FORCE_PASSWORD_LOGIN=true` keeps it on whatever this says.

## Sonarr and Radarr

On the **Sonarr, Radarr & Plex** page: the operator's own Sonarr and Radarr, reached the
other way, to tell them of a change and to read what they hold — and their Plex Media
Server, told of a change too. Written through `PUT /api/v1/admin/arr`, which checks an
address as an address before it keeps it. See [Connecting your Sonarr and
Radarr](sonarr-radarr.md#connecting-your-sonarr-and-radarr).

| Setting | Holds | Default | Set at |
| --- | --- | --- | --- |
| [`arr.sonarrUrl`](#arrsonarrurl) | text, or nothing | unset | server |
| [`arr.sonarrKey`](#arrsonarrkey) | a secret, never read back | unset | server |
| [`arr.radarrUrl`](#arrradarrurl) | text, or nothing | unset | server |
| [`arr.radarrKey`](#arrradarrkey) | a secret, never read back | unset | server |
| [`arr.plexUrl`](#arrplexurl) | text, or nothing | unset | server |
| [`arr.plexToken`](#arrplextoken) | a secret, never read back | unset | server |
| [`arr.pushRefresh`](#arrpushrefresh) | `true` or `false` | `false` | server |

### `arr.sonarrUrl`

Where this server reaches Sonarr, with its URL base when it has one: `http://sonarr:8989`.
Empty, Sonarr is not connected.

### `arr.sonarrKey`

Sonarr's API key, from its *Settings › General*.

### `arr.radarrUrl`

Where this server reaches Radarr: `http://radarr:7878`. Empty, Radarr is not connected.

### `arr.radarrKey`

Radarr's API key.

### `arr.plexUrl`

Where this server reaches the Plex Media Server whose libraries take their metadata from
[its provider](plex.md): `http://plex:32400`. Empty, Plex is not connected.

### `arr.plexToken`

That Plex Media Server's token, sent as `X-Plex-Token`. See [Telling Plex of a
change](plex.md#telling-plex-of-a-change).

### `arr.pushRefresh`

Ask Sonarr or Radarr to read a work again as soon as it changes here — a lock, an edit, a
sync, a refresh that changed it — rather than at their next refresh; and Plex, when it is
connected, to refresh the item. See [Telling them of a
change](sonarr-radarr.md#telling-them-of-a-change).

## Media

On the **Media** page, and read only when a store is configured (`AMS_MEDIA_STORAGE`). See
[Keeping the media](media.md).

| Setting | Holds | Default | Set at |
| --- | --- | --- | --- |
| [`media.store`](#mediastore) | `true` or `false` | `true` | server |
| [`media.serve`](#mediaserve) | `proxy` or `redirect` | `proxy` | server |
| [`media.people`](#mediapeople) | `true` or `false` | `true` | server |
| [`media.audio`](#mediaaudio) | `true` or `false` | `true` | server |
| [`media.webp`](#mediawebp) | `true` or `false` | unset | server |
| [`media.avif`](#mediaavif) | `true` or `false` | unset | server |

### `media.store`

Fetch and keep the media a work points at, as the work is stored.

### `media.serve`

How a copy kept in a bucket reaches a reader: `proxy`, through this server; `redirect`, sent
to the bucket's own address, signed for an hour. A copy on disk is always served by this
server.

### `media.people`

The cast's photographs too: one per person, many per work.

### `media.audio`

The themes: a Fan-Kai's, an anime's opening, the one Plex's theme library has for a series,
a few megabytes each.

### `media.webp`

Make the WebP copies the pages ask for, at the widths they ask for them — the first as a
picture is stored, any other the first time a page asks — and give the pages those rather
than the pictures themselves. Off until it is set, and the pages are given the originals,
whole; the copies made while it was on are kept until an administrator deletes them. See
[The copies the pages are given](media.md#the-copies-the-pages-are-given).

### `media.avif`

Make an AVIF copy of every poster, at 480 and 960 pixels, and of every background, at 1280
and 1920, each night at three — the task `media.avif`, also run by hand from **Tasks**,
where it can be given another time. A third lighter than a WebP copy of the same width, and
a second or two of a processor each to make: off until it is set. See [AVIF](media.md#avif).

## Cache

On the **Cache** page, one switch per space: off, a space answers nothing and keeps nothing,
and what it held expires. See [Caching](caching.md).

| Setting | Holds | Default | Set at |
| --- | --- | --- | --- |
| [`cache.items`](#cacheitems) | `true` or `false` | `true` | server |
| [`cache.searches`](#cachesearches) | `true` or `false` | `true` | server |
| [`cache.lists`](#cachelists) | `true` or `false` | `true` | server |
| [`cache.relay`](#cacherelay) | `true` or `false` | `true` | server |
| [`cache.sessions`](#cachesessions) | `true` or `false` | `true` | server |

### `cache.items`

Works, merged, as they are served.

### `cache.searches`

Searches, and pages of the catalogue.

### `cache.lists`

Whole lists relayed from a metadata service — IMDb's Top 250 is thirteen megabytes — kept a
day, apart from the searches.

### `cache.relay`

What the TMDB, TheTVDB and AniList relays were answered with this server's credentials,
shared between clients.

### `cache.sessions`

Who a session belongs to, kept a few seconds rather than read from the database on every
request. Memory alone.

## Schedules

On **Settings › Everything else**.

| Setting | Holds | Default | Set at |
| --- | --- | --- | --- |
| [`schedule.timeZone`](#scheduletimezone) | text | unset | server |

### `schedule.timeZone`

The time zone the schedules go by — the tasks' windows and cron expressions, the import
rules', and the night the AVIF copies are made on — by its name in the tz database:
`Europe/Paris`. Unset, UTC. On the nights the clocks change, a time they skip is run as they
do, and one that comes twice, once. The zones' rules come with the server: neither `TZ` nor
the machine's own is read. See [Tasks](interface.md#when-it-runs).

## Updates

On **Settings › Everything else**.

| Setting | Holds | Default | Set at |
| --- | --- | --- | --- |
| [`updates.check`](#updatescheck) | `true` or `false` | unset | server |

### `updates.check`

Once a day, or when the task `update.check` is scheduled for, and a minute after the start,
ask GitHub for this server's latest release, so the dashboard can say when a newer one is
out. What is sent is one anonymous `GET` to `api.github.com`, with the name and version
every request of this server carries — nothing about this instance or what it holds. Unset,
it is off.

## Error reports

On **Settings › Error reports**: each error the server writes, sent to a Sentry or a
GlitchTip as it happens. Off until a DSN is set, and taken at once, on every instance, when
one is. See [Watching the server](monitoring/README.md#error-reports).

| Setting | Holds | Default | Set at |
| --- | --- | --- | --- |
| [`sentry.dsn`](#sentrydsn) | a secret, never read back | unset | server |
| [`sentry.environment`](#sentryenvironment) | text | `production` | server |
| [`sentry.sampleRate`](#sentrysamplerate) | a whole number, `0` to `100` | `100` | server |

### `sentry.dsn`

The DSN of the Sentry or GlitchTip project the reports go to,
`https://<key>@<host>/<project>`, as the project's settings give it. A secret: written, and
never shown again. What is sent is the error line alone — its message, its fields, the
module that wrote it, the request it was written in and the `trace_id` that finds it in the
log and the traces — each text masked as the log masks a secret; no line before it, no
address of the caller. Cleared, nothing is sent.

### `sentry.environment`

The environment the reports are filed under, as Sentry sorts them: `staging`, `home`.

### `sentry.sampleRate`

The share of the errors sent, in percent: `100` sends every one, `0` none while the DSN is
kept.

## Backups

On **Administration › Backups**, which lists the archives and makes, downloads, deletes and
restores them, and under **Settings › Backups**. See [Backups](install.md#backups).

| Setting | Holds | Default | Set at |
| --- | --- | --- | --- |
| [`backup.schedule`](#backupschedule) | `off`, `daily`, `weekly` or `monthly` | `weekly` | server |
| [`backup.keep`](#backupkeep) | a whole number, `1` to `365` | `4` | server |
| [`backup.includeMedia`](#backupincludemedia) | `true` or `false` | `false` | server |
| [`backup.keepUpgrades`](#backupkeepupgrades) | a whole number, `1` to `20` | `2` | server |
| [`backup.beforeUpgrade`](#backupbeforeupgrade) | `true` or `false` | `true` | server |

### `backup.schedule`

How often the server makes an archive of its database: `off`, `daily`, `weekly` or
`monthly`, counted from the newest archive, whoever made it — one made by hand puts the next
off by as long. Off, archives are still made by hand, by the command line and before every
restore, and the dashboard stops asking for one.

### `backup.keep`

How many of the schedule's own archives are kept, the newest: after each run, those past
them are taken away. Those made by hand, by the command line or before a restore stay until
somebody deletes them.

### `backup.includeMedia`

Put the media kept on disk in the schedule's archives beside the database, each picture and
theme once. Off, an archive holds the database alone: what the providers gave is fetched
again as it is asked for, but a picture uploaded by hand is nowhere else, so back the media
directory up some other way. Media kept in a bucket are never in an archive: the bucket is
backed up as a bucket is.

### `backup.keepUpgrades`

How many of the archives made before upgrades are kept, the newest: when a new version
starts on a database its migrations have not reached, the database is archived as the
version before left it — `ams-…-upgrade-m0037.tar.zst`, the way back — and those past these
are taken away. They are counted apart: they never take the place of the schedule's.

### `backup.beforeUpgrade`

Whether that archive is made of a PostgreSQL too. An SQLite file is copied as a file, in
seconds; a PostgreSQL is copied row by row through SQLite, which takes a while on a large
catalogue, and an administrator who keeps `pg_dump`s of their own may prefer to turn it off.
`AMS_BACKUP_BEFORE_UPGRADE=false` starts without the archive on either engine — what to do
when one cannot be made, which stops the start rather than migrate without the way back.
