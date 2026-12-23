# Where the data comes from

Four sources are asked at once and merged into one entity:

| Source | Brings |
| --- | --- |
| **TMDB** | overviews, stills and translations, in the configured language |
| **TheTVDB** v4 | the season and episode numbering, absolute numbers, air-order hints, broadcast time of day, per-country certifications |
| **Skyhook** (Sonarr) / **api.radarr.video** | the same view the arr stack would have got on its own, including ratings it carries and TMDB does not |
| **Fanart.tv** | transparent logos, clearart and banners — artwork only |

Only TMDB is really needed to start. The rest are optional and on by default;
each costs one extra call per refresh.

The merge is field by field, in the order of the setting `sources.priority` — put
in order on the Sources page, and given its first value by `AMS_PROVIDER_PRIORITY`:

- **Scalars** take the first provider that has anything, so a lower-priority
  source fills a gap rather than overwriting an answer.
- **Artwork, alternative titles, ratings and translations** are unioned.
- **Credits** come from one provider; nothing identifies a person across
  providers, so a union would list the same actor twice.
- **Episodes and seasons** are the exception, and the one rule worth knowing.

## Whose episode numbering wins

The **list** of episodes and seasons always comes from TheTVDB, or from Skyhook
which republishes its numbering. Every other provider may fill fields on those
episodes; none may add one. The exceptions are two, both while TheTVDB gives
nothing to number a series by:

- a series TheTVDB stopped answering for, refresh after refresh: TMDB then numbers
  it in TheTVDB's place, until TheTVDB answers again — see
  [Who numbers a series](sonarr-radarr.md#who-numbers-a-series);
- a series TheTVDB no longer knows — it deleted it, merged it into another, or
  answers that it has no such series at two refreshes in a row: the numbering it
  was served by then is kept, frozen as the aired numbering, and the episodes that
  air afterwards are placed after it, from TMDB's own numbering, else from TVmaze —
  or, for a series merged into another, from TheTVDB under the id it kept — see
  [A series TheTVDB no longer knows](sonarr-radarr.md#a-series-thetvdb-no-longer-knows).

This is not configurable, because it is not really a preference. A client
addresses a series by its TVDB id and expects the numbering that goes with it,
and the providers do not agree on where seasons end — so serving TMDB's
boundaries under a TVDB id makes Sonarr map files to the wrong episodes.
`numbering.fallbackAfter` only says how long TheTVDB's silence is waited out
before the first, and turns both off at `0`.

Taking the union of both is worse still: episodes that are the same hour of
television sit at different numbers in each scheme, so none of them match and
every one is kept twice. That is not hypothetical — it is what this server did
before the rule existed, and for *One Piece* it answered with 2352 episodes for
a show that has 1179.

TMDB's numbering is not thrown away for all that: it is kept beside TheTVDB's, as
an order a client can ask for — see [TMDB's own numbering](#tmdbs-own-numbering).

What TMDB says of each episode — its id, its synopsis and still where TheTVDB has
none, its text in other languages — goes to the episode it is, not to the one of
its number. Where the two number a series apart (TMDB's 1×09 of *One Piece* is
TheTVDB's 2×01), each of TMDB's episodes is paired by the day it aired:
- with the one of its number when the two aired within a day of each other;
- else with the one TheTVDB lists that day, by its rank in the day when both
  list a double bill;
- else with the one of the day before or after.

One the day speaks against, and that nothing else claims, gives nothing.

What TMDB says of a season — its name, synopsis, first day, id, pictures and
names in other languages — goes to TheTVDB's season of its number only where its
episodes, paired so, are that season's and no other's: TMDB's sagas of *One
Piece* lend TheTVDB's arcs nothing.

Measured against the live APIs with all four providers configured:

| Series | Numbered episodes | With absolute numbers | With overviews |
| --- | --- | --- | --- |
| Breaking Bad | 62 | 62 | 62 |
| Attack on Titan | 89 | 89 | 89 |
| One Piece | 1179 | 1178 | 1178 |

Removing TMDB and leaving the other three changes none of those counts — that
is the point of the rule — but costs the artwork TMDB carries: Breaking Bad
drops from 82 images to 69.

A real Sonarr 4.0.20 served by this server stored those same counts with no gap
in the absolute numbering. A real Radarr 6.4.4 searched by id and by text and
added films with their studio, genres, certification and IMDb/TMDB/Trakt
ratings. Jellyseerr's ten TMDB endpoints all answer through the relay.

**Enrichment** is asking a provider on every fetch and merging what it says.
It is on by default and costs one extra call per refresh per provider. **Fallback**
is asking only when nothing else could answer, so with enrichment on it never
fires — the answer is already in hand, and a second call would buy it twice.

Both are settings, changed under **Settings** without a restart; the `AMS_*`
variables only seed them the first time the server starts.

A series search asks two sources every time and the others only while nothing is
found. What is already stored and TMDB's results are both asked for and merged,
the catalogue's first — TMDB is asked even when the catalogue holds the series —
then, only while those two found nothing, TheTVDB (`tvdb.searchFallback`), then
Skyhook (`skyhook.fallback`). So a series TMDB has never heard of is still found,
and a deployment with no TMDB key at all still answers. Fankai's productions,
with Fankai on, are searched beside the rest whatever they found. When nothing is
found and a source that could have found it did not answer, the search fails with
`502` rather than answer an empty list, which Sonarr would read as "no such
series" — unless TVmaze's index is kept (`tvmaze.index`), which then lists the
series it finds by that name: see [TVmaze's index](#tvmazes-index). A film search
asks the catalogue, TMDB and, with `radarr.enrich` on, Radarr's own service, and
merges all three.

> If you redirect `skyhook.sonarr.tv` or `api.radarr.video` at this server
> through your **resolver** rather than per container, it resolves those names
> to itself and would call itself forever. It detects that and answers `508`
> with the fix in the message — but point the upstreams elsewhere, or turn
> enrichment off, when that is your setup.

### TMDB's own numbering

TMDB cuts some series' seasons otherwise than TheTVDB does — One Piece into more
of them, a season that aired in parts into as many — and the merge numbers the
series as TheTVDB does. TMDB's own numbering is kept all the same, as an order
beside the aired one: `tmdb-aired`, *TMDB (aired)*, written again at every refresh
that reads TMDB's seasons, at no extra call, and kept as it was for a season TMDB
could not give that time. Its places are TMDB's season and episode numbers, each
carrying TMDB's record of the episode and naming the episode the series holds for
it: the one of the same TMDB id when the two aired the same day, give or take one
— the merge gives an episode TheTVDB numbers the TMDB id of TMDB's at the same
numbers, which is another episode where the two number the series otherwise — or
else the one episode the series holds that aired the day TMDB's did, when that day
has one on each side. A place no held episode is known for is served as TMDB
describes it.

It is offered where the client's real source offers TMDB's numbering: on the site
and in the editor, and to Plex, whose TMDB agent offers *TheMovieDB (Aired)*.
TheTVDB's documents have no such order, so the season types of Sonarr's
`/v2/tvdb` and of the TheTVDB relay do not list it; asked for by its key, it is
answered all the same. It is what Skyhook's TMDB edition numbers a series by — see
[Sonarr v5 by TMDB's id](sonarr-radarr.md#sonarr-v5-by-tmdbs-id) — and, like any
order, it can be frozen as the aired numbering. It changes nothing of who numbers
the series: TMDB does so in TheTVDB's place only while TheTVDB does not answer for
it, `numbering.fallbackAfter` refreshes in a row — see
[Who numbers a series](sonarr-radarr.md#who-numbers-a-series).

A series held from before it was kept gains it at its next refresh, or the first
time a client asks for the series in it, which reads TMDB's seasons once.

### TMDB's episode groups

The aired order is not the only one a series is numbered by: TheTVDB keeps a
DVD order and others beside it, and TMDB's members group a series' episodes
otherwise too — an original air date, an absolute order, a DVD's, a streaming
service's, a story's, a production order, a channel's: TMDB's types 1 to 7. The
groups come with the series at each refresh, in the same call
(`append_to_response=episode_groups`), each kept as an order still to be read,
under `tmdb-` and its id, with its name and the count of episodes TMDB lists it
with. A group is read — one more call to TMDB, once — by the refresh that lists
it, four at a time; read again when the count TMDB lists it with moves. One that
could not be read then is read the first time it is asked for, by Sonarr v5 in
its season type, by Plex in its episode order or by the TheTVDB relay, or at the
next refresh: the editor and a season's page show what is kept, and ask TMDB
nothing. A group of a type this server does not know is left out.

A group's episodes are TMDB's own: each names the episode the series holds by its
TMDB id, or is served as TMDB describes it where the series holds none. A group
cannot cut or join episodes, and neither can an order here.

TheTVDB and TMDB often keep the same order twice — a DVD order, an absolute one.
Clients are offered it once: the one from the source that numbers the series
(TheTVDB, unless TMDB numbers it in its place) always is, and the other's beside
it only when it holds more episodes; one of the aired kind is offered beside the
aired order only when it holds more episodes than the series does. TheTVDB's further orders —
`alternate`, `regional`, `altdvd`, `alttwo`, each the series' own — and the orders
made here are each offered whatever else there is. One not offered is still
answered when it is asked for by its key. See [Orders](sonarr-radarr.md#orders).

## Who gave what, and asking one source again

Every refresh records, field by field, which provider's value was kept, which
others said the same and which said otherwise; the pictures are counted by
source, and the episode list names whoever numbered it. The work editor shows
it beside each field: the provider's name, **Multi-sources** with the count
when several agree (Skyhook is not counted beside the TheTVDB it
republishes), **Locked** for an edit by hand, **Kept** for a value no source
gives any more, **No source** when nobody gave one. None of this reaches a
visitor. **Administration › Sources** lays out the rules themselves: who can
supply what, in the configured order, and who replaces the rest.

The editor's **Sources** panel asks chosen providers again, and only them. The
others are handed back what they gave last time, so the ordinary merge weighs
the fresh answers against them by the ordinary priority: a sync from TheTVDB
alone takes its new runtime without handing it a title TMDB outranks it on.
Locked fields do not move, the refresh schedule and the work's identifiers
stand, and the episode list stays whoever numbered it unless that provider
gives one anew. Some sources come along with the ones asked: TVmaze with the
provider that numbers the episodes, whose broadcast instants it corrects, and
that provider with any source that fills the episodes in, so the list is
merged as a refresh merges it. A sync that finds the work written by something
else meanwhile — a refresh, another sync — writes nothing and says so. A work
refreshed before this was recorded needs one full refresh first. The same through the API: `GET /api/v1/items/{id}/provenance`,
`POST /api/v1/items/{id}/sync` with `{"sources": ["tvdb", "fanart"]}`, and
`GET /api/v1/sources/rules`.

## Further sources

Nine more, each off until switched on under **Settings → Further sources**.
None needs a key; Plex's theme library is asked with a Plex account token.

| Source | Brings | Costs |
| --- | --- | --- |
| **TVmaze** | the moment each episode aired; with its index read (`tvmaze.index`), every series it lists, which a series search lists when the providers do not answer, and each series' weight, which goes into [the popularity worked out here](#the-popularity-worked-out-here) | two calls per series fetch; for the index, some four hundred the first time and seventeen hundred a week after |
| **AniList** | its score, the romaji, native and English titles and synonyms, the main studio, an adult flag — for anime | one call per anime fetch |
| **MyAnimeList** | its score and titles — for anime; through its own API when `AMS_MAL_CLIENT_ID` is set, through [Tenrai](https://api.tenrai.org/documentation) otherwise, a mirror written to Jikan's schema (`AMS_TENRAI_UPSTREAM`), and through a Jikan of your own (`AMS_JIKAN_UPSTREAM`) when neither answers (`mal.fallback`, on) — Jikan's public API closed on 1 October 2026 | one call per anime fetch |
| **IMDb** | IMDb's rating, for every work with an IMDb id; with its titles read (`imdb.akas`), the titles a film goes by in each region, which Radarr is given; with its episodes read (`imdb.episodes`), each episode's IMDb id, in its `.nfo` document, and its IMDb rating, on its page | one download a day for the ratings; one a week each for the titles and the episodes |
| **Fankai** | the Fan-Kai productions — anime recut into films, each as a series with its sagas as seasons — from Fankai's own metadata service | one call per saga, and three more per production fetch |
| **Wiki Fankai** | for each Fan-Kai, the anime it was cut from and the Fan-Kai that follows it — only while Fankai is on | one call per Fan-Kai fetch |
| **AnimeThemes** | the theme music of an anime series: the opening it began with | one call per anime fetch, and the sound once, a few megabytes, where [the media store](media.md) keeps the themes |
| **Plex's theme library** | the theme music of a series: the half minute Plex's own agent gives it, for about six series in ten — with a Plex account token (`AMS_PLEX_TOKEN`), and only where [the media store](media.md) keeps the themes | one lookup per series, remembered thirty days, and the sound once, a megabyte or so |
| **Wikidata** | the links its items make between the sites' ids (`wikidata.enabled`), which lead an id a client asks by to the work held here under another | eighty-eight short queries a week |

TVmaze's servers take fifteen to twenty seconds, now and then, over what their
cache does not hold — the first lookup of a series — whatever the pace of the
calls. A refresh or a seed gives TVmaze a minute and asks once more after a
pause; a client waiting on this server gives it twenty seconds, and the fetch
goes without it. Its API keys are not asked for: they open its user API, a
premium member's own data, and change nothing of the public one's limit, which
is per address.

None of the first four changes the shape of an answer: Sonarr and Radarr are
served the same fields as before, some of them now more accurate. Fankai adds
works instead — ones no other source has.

**TVmaze corrects `airDateUtc`**, the moment after which Sonarr counts an
episode as aired. TheTVDB keeps one broadcast time per series and Skyhook stamps
it on every episode, so a show that changed slot is wrong for everything before
the change. TVmaze keeps a time per episode. Measured against Skyhook: all 62 of
Breaking Bad's episodes are placed at 21:00 ET, where 54 aired at 22:00 — the
last eight did air at 21:00, and on those it is TVmaze that is an hour late —
and 35 of The Big Bang Theory's move, season 3 having aired on Mondays at 21:30
rather than Thursdays at 20:00. Its time is taken only where its broadcast date
matches TheTVDB's for the same season and episode. It never adds, removes or
renumbers an episode.

**AniList and MyAnimeList** are asked about one entry: the one that stands for
the whole work, as the [Fribb anime-lists](https://github.com/Fribb/anime-lists)
id map places it — the first season's, for a series both sites split by cour.
The map is downloaded weekly while either source is on, and it also answers
Sonarr's `mal:` and `anilist:` searches, which is how its AniList and
MyAnimeList import lists find a series; those used to find only series already
stored here. Neither site is ever used for numbering. Sonarr ignores
alternative titles, so the romaji ones serve Radarr, which matches anime film
releases against them, and this interface. For anime, their main studio
replaces TMDB's, which is only the first production company TMDB lists.
AniList's score is its `weightedScore`, out of a hundred, shown out of ten;
`averageScore`, the same figure under the name AniList deprecated, stands in
when it is missing, and is no longer asked for once AniList stops knowing it.
Its relations are the third version of its list, `SAME_UNIVERSE` included: a
work set in the same universe is shown after those sharing a character.

The same map places every other entry of a series on its episodes: an entry
runs from the episode after its offset in its TheTVDB season up to where the
season's next entry starts, and is described from those episodes as the work
serves them, corrections included — how many, how many have aired, its first
and last day, whether it is still airing, the quarter it premiered in, the
next episode by its number within the entry — and named as the work's sources
named it beside the work, a first season naming its sequel. Nothing of it is
stored: it is worked out on every read. Two entries the map starts at one place
are told apart by their kind, a television series before a film or a special
filed beside it; two of one kind, and a special the map gives no place or
MyAnimeList no count of episodes, are left unplaced rather than guessed at.
MyAnimeList describes each entry in its own words — its titles and synopsis,
how many episodes it is to have, how far it has aired, its type, what it was
adapted from, its studios and the entries related to it — read from what it
answered at the work's last refresh for the work's own entry, and asked of it,
in full, for the others when the season chart is asked to describe them.

**IMDb's rating** is what Sonarr is given for a series — Skyhook's rating is
IMDb's, republished — and otherwise the rating with the most votes behind it.
The daily list keeps that figure current and supplies it when Skyhook and
Radarr's service are off. Only the ratings of works stored here are kept, and
the list is fetched again within the hour when works are added.

### IMDb's titles by region, and its episodes

Two more of IMDb's lists, each off until switched on under **Settings ›
Further sources** — `imdb.akas` and `imdb.episodes` — and each downloaded
weekly, as the tasks *IMDb titles by region* and *IMDb episodes*: run on their
own once switched on, run by hand from the Jobs page, given a window or a cron
expression there like the other lists. The titles are half a gigabyte, three
gigabytes and sixty million lines unpacked; the episodes fifty-five megabytes,
ten million lines. Neither is ever held whole, in memory or on disk: the
download is read as it arrives, a line at a time, and only the lines of the
works held here are kept, written a batch of works at a time so that nothing
else waits on the database meanwhile. A run says how far it has got on the
Jobs page, and can be stopped there: the works it reached keep what it wrote,
the others what they had, and the schedule leaves the list alone for an hour
at least — until its weekly turn, once it has landed before.

- **The titles by region** (`title.akas`): of each work held, the titles IMDb
  displays in each region (`imdbDisplay`), the title it was first released
  under (`original`), and the ones it lists as alternatives — not its working,
  festival, video or DVD titles, nor the literal translations. Radarr is given
  a film's titles in the regions `imdb.regions` names — `FR, BE, CA`, or IMDb's
  own `XWW`, the world in English — among its alternative titles, after
  TMDB's, and each title once: Radarr matches a release's name against every
  one of them. Unset, `imdb.regions` is the country of the language a Radarr
  is answered in, `fr-FR` giving it the French titles; it can be set for the
  server, for a key or for an address rule. Nothing else is given them: not
  Sonarr, where each alias would cost every search one more query; not the
  search, the feeds, the exports or the site.
- **The episodes** (`title.episode`): of each series held, the episodes IMDb
  numbers. An episode of the catalogue is matched to IMDb's of the same season
  and the same number in the official order — the order the series is stored
  in, TheTVDB's aired order as a rule. Neither TMDB's answers nor TheTVDB's,
  as this server reads them, give an episode an IMDb id of its own (TMDB keeps
  one per episode behind a request per episode), so the numbers are the only
  way to tell, and the match is said to be the less sure for it. Where the
  numbers are known to part, nothing is taken, since a wrong id in a media
  library is worse than none: a number IMDb gives two of its episodes, the
  specials, and a season — other than the series' last, which IMDb is often
  a few episodes behind on — in which IMDb numbers fewer episodes than are
  held here, as where TheTVDB splits an hour-long episode in two and IMDb
  does not (The Office's fourth season: nineteen here, fourteen on IMDb, and
  every number past the first such episode another episode there). Measured
  on a catalogue of twenty series: every episode of The Simpsons, Lost, Game
  of Thrones and Breaking Bad matched; an anime IMDb numbers straight through
  matched in its first season alone. A matched episode's `.nfo` document
  carries `<uniqueid type="imdb">`, after TheTVDB's and TMDB's; its page shows
  IMDb's rating of it — the ratings' daily list keeps the episodes' too while
  the episodes are read, and catches up within the hour after they are — with
  *by number* beside it, and a link to IMDb's page of the episode.

The lists downloaded whole — the anime identifiers, IMDb's three, TVmaze's index
and Wikidata's links — are on **Administration › Sources** too, under *Lists
downloaded whole*: what each
brings, whether it is on, when it last landed and how many rows it kept, how
its last run went and when the next one is due (`GET
/api/v1/sources/datasets`, for whoever may edit the catalogue).

**Fankai lists the Fan-Kai productions**: anime recut into films by the
[Fankai](https://fankai.fr) team, which neither TheTVDB nor TMDB carries. Each
production is a series, its sagas are its seasons, and its films are its
episodes, numbered as Fankai names its files — `Horimiya
Kaï.S01E02.MULTI.1080p.x265-FANKAI.mkv` is season 1, episode 2, and a second
saga carries on from the first: `S02E08` is the eighth film. A production turns
up in Sonarr's search under its own name — *Naruto Shippuden Yabai*, *Black
Lagoon Henshū* — or as `fankai:` and its id, and on the import page; nothing is
fetched until it is asked for, so Fankai's catalogue never lands here whole.
Sonarr is handed an id of this server's own, Fankai's plus 200 000 000, the way
a TMDB-only series gets one; Plex, Jellyfin and Kodi get the production through
the NFO export, with Fankai's id as a `uniqueid` and its theme music beside
it as `theme.mp3`, which a work's page also plays on demand. The kaïeur and the voice cast
are its credits; the kind of recut — Kaï, Yabai, Henshū — is a tag rather than
a genre. One call a second, and the listing is kept and revalidated by its ETag.

Fankai's id is its metadata service's. The website numbers its productions
otherwise — *Horimiya Kaï* is series 33 of the one and production 101 of the
other, where 33 is *Black Lagoon* — behind a sign-in, and nothing public says
which page is which. So the id is shown without a link, and a production's
homepage is its page on the Fankai wiki below, when that source is on.

**The Fankai wiki says what each Fan-Kai was cut from.** Fankai's service
leaves a production's ids blank; the community's wiki, at
[fan-kai.fandom.com](https://fan-kai.fandom.com/fr/), links each one's AniList
and MyAnimeList entries and names the Fan-Kai that follows it. With it on, a
Fan-Kai's page leads to its anime — to the anime's own page once Sonarr holds
it — and to the next Fan-Kai, and the anime's page leads back to every Fan-Kai
cut from it. The wiki keeps a page per cut, so a production is matched on its
name and on its kaïeur, never on a guess between two. With AniList on too, the
anime's title, year and poster come from there. The ids are never given to the
Fan-Kai itself: sharing one would merge it into the anime.

The lists and their last download are shown under the switches, with a button
to download one now rather than wait for its turn, and every download is a job.

### AnimeThemes

With `animethemes.enabled` on, an anime series is given the opening it began with
as its theme music, from [AnimeThemes](https://animethemes.moe), a catalogue of the
openings and endings of anime kept by volunteers. The series is found by the
MyAnimeList or AniList entry of its first season, never by its title: by the anime
identifier list, which the switch keeps downloaded, or the entry locked on the work.
Of its openings the first is taken, in its first version, and a recording free of the
episode's own sound before one that is not; of an anime with no opening, its first
ending. Films are given none.

The sound is an Ogg file of a minute and a half, three megabytes or so. Kept by
[the media store](media.md) when it keeps the themes, else given by AnimeThemes' own
address, it is played on the work's page, given to Plex as the series' theme, and
written beside the show by [the export](exports.md) as `theme.ogg`. A theme chosen by
hand, or an address locked in `themeMusic`, is kept over it.

A series that is no anime has no theme from AnimeThemes: one given by hand, or the one
[Plex's theme library](#plexs-theme-library) has for it. The other lists of themes are
of links to YouTube.

### Plex's theme library

With `plex.themes` on, a series is given the theme Plex's own agent gives it: half a
minute of MP3, from the library Plex keeps for its media servers. Plex's online service,
`metadata.provider.plex.tv`, is asked which show an id stands for — TMDB's id, else
TheTVDB's, else IMDb's — and its answer names the theme where Plex has one. Plex's
cloud alone: a Plex Media Server is never called, yours included.

**This source needs the media store switched on** — `AMS_MEDIA_STORAGE`, which is `off`
until set, and the store keeping the themes (`media.store`, `media.audio`). The address
Plex gives for a theme is signed and expires, so it is nothing a work can keep: the file
is fetched once and kept, and the store is where. It needs a Plex account token too.
Without either, nothing is asked, and the **Sources** page shows the source off.

It is asked with a Plex account token, which `AMS_PLEX_TOKEN` gives: yours, of an
account of your own. The token is sent to that one service, in a header and never in an
address; it is read from the environment alone, so it is in no setting, no backup and
nothing the MCP server reads, and it is masked wherever the log or an error would write
it: an answer of Plex's that says it back is rid of it before it is cut down to a
message. Of what Plex answers, this server keeps what it reads again and nothing else —
when it asked, by which id, and the theme's address without its signature.

The address Plex answers with is signed and expires, and answers 403 without its
signature: nothing a work can keep. So the sound is fetched at once — from
`tvthemes.plexapp.com`, over https, with no token, and from nowhere else, whatever the
answer names — and kept by [the media store](media.md). The work keeps the
theme's address without its signature, as the name the copy is filed under, and is
served the copy. From there the theme is one like any other: played on the work's page,
given to Plex as the series' theme, written beside the show by
[the export](exports.md) as `theme.mp3`, counted among the media kept, and gone with the
work. The copy is all there is to give: a series whose copy the store does not hold has
no theme — on its page, for Plex, in the API or in the export — rather than an address
that answers nobody.

One lookup per series, the first time it is refreshed with the source on, and what Plex
said is remembered thirty days: a series it has no theme for is not asked about at every
refresh, nor one whose theme is kept. A sync that names the source asks at once. The
lookups are a second apart; Plex allows five hundred in a window it does not name. A
store emptied loses the sounds with the rest, and each series asks again at its next
refresh.

A series fetched while a client waits for it — Sonarr adding it, Plex matching one this
server did not hold — waits five seconds on Plex at the most, for its turn, the lookup
and the sound together. Past that it is stored without its theme, nothing is remembered
of Plex, and its next refresh, which nobody waits on, asks again and takes the time it
needs.

A theme chosen by hand comes first, then Fankai's, then an anime's opening from
AnimeThemes while that is on, then Plex's: [the order of the sources](editing.md#the-order-of-the-sources),
in which `plex` is last unless moved. Plex is asked only where its theme could be the
series' — not for one a source before it gave a theme this time, nor for one whose
theme somebody chose — so an anime is given Plex's MP3 while AnimeThemes is off or has
no opening for it. A film is never asked about: Plex keeps themes for series alone.
Switched off, or left without its token or its store, the source gives nothing, and a
series loses the theme it had from it at its next refresh.

Measured in December 2026 on a library this server already described: of fifteen series
none had a theme here, and Plex has one for ten. Plex documents none of this, and it
changed once already: until December 2026 the library answered
`tvthemes.plexapp.com/<TheTVDB id>.mp3` to anybody. It may change again, or close; a
lookup that fails leaves a series the theme it has.

### TVmaze's index

With `tvmaze.index` on, the server keeps TVmaze's index of every series it lists —
some ninety thousand — and reads it again weekly, as the task *TVmaze's index*
(`import.tvmaze`): the first time page by page (`/shows?page=N`), some four
hundred pages, a hundred-odd megabytes and four minutes; then only the series
TVmaze lists among those it changed since (`/updates/shows`), each read again by
its id — some seventeen hundred a week; after a month without a reading, the pages
again. Of each series it keeps its name, its kind, its language, its status, the
days it began and ended, its network or else its web channel, with the country,
its TheTVDB, IMDb and TVRage ids, its weight — how closely TVmaze's readers follow
it, from 0 to 100 — and when TVmaze last changed it: no synopsis, no picture. Every
call goes through the door the series fetched one by one take, half a second
apart, which keeps both under TVmaze's twenty calls in ten seconds, a `429` waited
out for as long as it asks; a client's request takes its turn between two of the
reading's. A reading can be stopped on the Jobs page, and says how far it has got:
what it wrote stays, and the next one goes on from there. A series is forgotten
only once a whole reading of the pages went without it, or when TVmaze answers
`404` for it; one TVmaze lists in a shape that cannot be read is passed over and
kept as it was. A reading of the pages that finds fewer than half the series kept,
or ends more than a thousand ids below the highest kept, fails and forgets none.

The index is kept whole, since it is for the series not held yet, and read from
the database alone: TVmaze is never asked while a client waits. A series search
that finds nothing while a source that could have found it did not answer —
TMDB, TheTVDB or Skyhook — lists the series the index finds by that name, the best
first: a name that is the term, then one that starts with it, then one with a word
that does, TVmaze's weight deciding between names alike, and a year at the end of
the term read as the one the series began. A lookup by `tvdb:`, `imdb:` or `tmdb:`
the providers could not answer lists the series the index files under that id —
under TMDB's, through [Wikidata's links](#wikidatas-links). Each series is listed
under its TheTVDB id, which Sonarr adds a series by, and one TVmaze knows no
TheTVDB id for is left out; none is kept here, and Sonarr asking for the series by
that id is answered once the providers answer. Only where the index finds nothing
either is the search a `502`. Each series' weight goes into
[the popularity worked out here](#the-popularity-worked-out-here).

### Wikidata's links

With `wikidata.enabled` on, the server keeps the links Wikidata's items make
between the sites' ids — IMDb's, TMDB's, TheTVDB's, TVmaze's, AniList's,
MyAnimeList's and AniDB's — and reads them again weekly, as the task *Wikidata's
links between ids* (`import.wikidata`): Wikidata's query service
(`AMS_WIKIDATA_ENDPOINT`) is asked for each of TMDB's films and series, TheTVDB's
series and films, AniList, MyAnimeList, AniDB and TVmaze, each with the IMDb id
beside — each site in eleven queries, its ids by their last digit and what ends in
none, since the largest asked whole came to the sixty seconds the service gives a
query and were cut — one after the other with a pause between them, a few minutes
in all, under a `User-Agent` that names this server, as Wikimedia's policy asks. A
reading is kept only once every query has answered whole and none lists fewer than
half the ids kept of its site; until then the links read before stay, and only
what changed is written. In November 2026 that was a million links on 360,000
items: some thirty-six megabytes in SQLite, a hundred in PostgreSQL.

The links only ever find ids. They are read from the database, Wikidata being
asked nothing while a client waits, and nothing of a work is written from them.
They serve where the id a client asks by leads to nothing held here:

- **to the work held under another of its ids**: TMDB's `/3/find` by an IMDb,
  TheTVDB or Wikidata id, in any mode of the relay; TheTVDB's search by an id
  elsewhere (`search/remoteid`) with `tvdb.relayMode` set to `local-first` or
  `local-only`; Sonarr's and Radarr's `imdb:` and `tmdb:` terms; an AniList entry
  the catalogue ties to no AniList id, with `anilist.relayMode` set to either — see
  [Answering from the catalogue](relays.md#answering-from-the-catalogue);
- **to the ids a work is fetched by**, where TMDB does not answer, has no key, or
  knows no work by an IMDb id: TMDB is asked by the TMDB id the links give, and for
  a series TheTVDB by theirs;
- **to a series of TVmaze's index**, for a lookup the providers could not answer.

They never change the id a client holds a work by. A work held is answered as it
is held, under the id its clients know it by: a series TMDB alone names keeps the
number made of TMDB's id, and its numbering, though the links know its TheTVDB id.
A work is fetched by the ids they give only where nothing is held under the id
asked, nor under one they give: the work fetched is a new one, which no client
holds yet. Nor do they serve `tvdb:`, or Sonarr and Radarr asking for a work by the
number they hold it under, which are how they ask again for the works they hold:
a work found through the links there would be served under another number than
the one asked.

### The popularity worked out here

TMDB gives every work it lists a popularity, and the catalogue's lists are in its
order: *Most popular* on the site, `sort=popularity` in the API, works alike in a
search, and the works in the same vein a work's page offers. A work TMDB gives none — one entered by hand, or every work of a
catalogue TMDB does not serve — is given one here, worked out for the works held
alone from two things the server reads anyway: TVmaze's weight of a series, from
its index (`tvmaze.index`) or else from its answer for the series
(`tvmaze.enabled`), and how many votes IMDb's daily list (`imdb.enabled`) sees a
work gather a day over the last week, the counts of each work held being kept
eight days. Each is put between 0 and 10 — the weight in tenths, the votes by their
logarithm, ten for some twenty-two thousand a day — and a work with both takes the
mean of the two. That figure is placed on TMDB's scale: at the rank it has among
the figures of the works held of its kind, among TMDB's popularities of the same
works — of every kind where one kind has fewer than twenty, the figure times ten
where TMDB gives fewer than twenty in all — so that a list in TMDB's order takes
the work where it belongs. It is worked out again after each reading of IMDb's
ratings or of TVmaze's index, and once a day besides, by the instance that leads;
the log says what it came to.

It never stands for TMDB's figure. It is kept only for a work TMDB gives none, the
lists sort on whichever a work has, and every answer that carries a popularity —
the native API, a document in TMDB's shape, Radarr's — carries TMDB's where the
catalogue holds it. Where it holds none, the one worked out here stands in, also
for a work whose TMDB record was never read because TMDB does not serve the
catalogue: the rest of its document in TMDB's shape comes from other sources
already, and a `0` would tell the client nothing. AniList's own figure, a count of
its members, is another thing, and this one is never written in its place.

## Terms of use

Each source answers under terms of its own, and the catalogue is built to stay
within them. What this server does with a source's data is the same for every
one: it keeps a copy of what the source answered for the works it holds — a
work is fetched when a client or a person asks for it, never a catalogue
wholesale, but for two lists of open data kept whole once switched on, TVmaze's
index and Wikidata's links — refreshes that copy on the schedule above, hands it
to the clients it serves, and never uses it to train a model. Since 0.8.0
the TMDB, TheTVDB and AniList relays can also pass a client's own key through,
so a client that holds one answers under its own agreement rather than the
operator's. Every public page credits the sources that are on, with the
notices TMDB and IMDb require; **Administration › Sources** names each source's
terms with a link to them.

One switch does hand the catalogue to models: the MCP server (`mcp.enabled`),
off until an administrator turns it on, lets the agents — large language
models — given a key read it, TMDB's titles, overviews and credits included.
TMDB's API terms forbid using its content "in connection with" an AI
application (§1.C) and count an LLM chatbot as commercial use (§2.A). The panel
that switches it says so beside the switch, and the log warns at each start
while it is on; see [The API](api.md#connecting-claude-code-or-open-webui).

- **TMDB** allows non-commercial use with its notice shown to readers, and
  nothing kept for longer than six months. The refresh intervals can be set
  longer than that — an ended series is kept a week by default and may be kept
  ten years — so the sweep makes up the difference on its own: a work whose
  last refresh is more than 180 days old is asked of TMDB again, by a *light
  refresh* — TMDB alone, as a sync asks it, the other sources keeping what they
  last gave — taken after the works that are due, within the same batch. A work
  without a TMDB id, one entered by hand or one switched off is left alone, and
  one TMDB does not answer for is tried again, in full, after the usual backoff.
  The run's entries say which works were refreshed lightly, and the
  [`refresh.ttlContinuing`](settings.md#refreshttlcontinuing) and
  [`refresh.ttlEnded`](settings.md#refreshttlended) settings say so under the
  field. TMDB's logo, which its terms ask for beside the notice, is a brand
  asset TMDB distributes itself; the footer carries the notice and a link.
- **TheTVDB** is free below $50,000 a year of revenue, with a credit and a
  direct link shown to end users: the footer carries both.
- **TVmaze**'s data is CC BY-SA 4.0, credited on every page with the licence
  named, while TVmaze or its index is on.
- **Wikidata**'s data is CC0, free to reuse with no credit asked. Its query
  service is asked one query at a time, by a client that names itself, as
  Wikimedia's policy wants.
- **AniList**'s API is free for non-commercial use, and forbids hoarding or mass
  collection, use as a backup or a data store, and use within a competing list
  or tracker service: this server asks about one work at a time, for the works
  its clients hold, and lists nothing of a person's.
- **MyAnimeList**'s API agreement forbids redistributing the API. Jikan, the
  unofficial mirror this server asked when no client id was set, closed its
  public API on 1 October 2026; the chain is now the official API, then
  [Tenrai](https://tenrai.org), a mirror written to Jikan's schema, then a Jikan
  address for whoever runs their own. Tenrai's terms allow caching and private
  proxies and forbid offering it to third parties as a competing API; the footer
  names it while it serves.
- **Fanart.tv** asks for a project key and credit where its pictures are shown.
- **IMDb**'s datasets are for personal, non-commercial use, with the sentence
  IMDb asks for on every page, and are not to be "republished … to create any
  kind of online/offline database of movie information" beyond one person's
  own use. So the server keeps of them only what concerns the works it holds,
  and gives each part only where its operator's own clients ask about one
  work: Sonarr a series' rating, Radarr a film's titles in its regions, a
  media library an episode's IMDb id in its `.nfo` document, the site an
  episode's rating. What came of the titles and the episodes is kept out of
  everything the server hands out in bulk or for other servers to follow —
  the search index, `ids.txt` and the Atom feeds, the Kometa file, the
  relays: the regional titles live apart from the alternative titles for that
  reason. The lists are downloaded from IMDb's own server, as the terms ask,
  and never scraped from its site.
- **Fankai** publishes its metadata for its own productions, and is asked about
  one at a time; the Fankai wiki's content is CC BY-SA.
- **AnimeThemes** is a volunteers' project, for non-commercial use. It is asked
  one query per anime, under its ninety a minute, and of the sounds it holds the
  one opening a series is given is fetched, once.
- **Plex's theme library** is Plex's own service, asked with your Plex account
  and under Plex's terms of service: one lookup per series, a second apart, and
  the theme it has for it fetched once. Plex publishes no API for it and makes
  no promise about it.

Each source has its own switch, and a source switched off is asked nothing and
credited nowhere; what it gave while on stays as it is. The further sources are
settings — `tvmaze.enabled`, `anilist.enabled`, `mal.enabled`, `imdb.enabled`,
`imdb.akas`, `imdb.episodes`, `tvmaze.index`, `wikidata.enabled`,
`fankai.enabled`, `fankai.wiki`, `animethemes.enabled` and `plex.themes`, under **Settings › Further sources** — as
are Skyhook's and Radarr's services (`skyhook.enrich`, `skyhook.fallback`,
`radarr.enrich`, `radarr.fallback`). TheTVDB and Fanart.tv are on while they
have a key and `AMS_TVDB_ENABLED` or `AMS_FANART_ENABLED` is not `false`; TMDB
is on while it has a key.
