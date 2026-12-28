# The relays: TMDB, TheTVDB and AniList

Clients that ask TMDB, TheTVDB or AniList themselves — Jellyseerr and Overseerr,
Yamtrack, Jellyfin's TheTVDB plugin, the anime trackers — reach those services
through this server once their names resolve here. Each request is handed on to
the real service, and its answer is handed back with the fields locked in this
catalogue written in; or, where an administrator chose so, TMDB's, TheTVDB's and
AniList's relays answer the works this catalogue holds themselves, in the service's
shape, and ask the service for the rest — or answer from the catalogue alone, and
never ask it. The routes are the TMDB relay (`/3/*`, and the public lists of
`/4/list/*`), the TheTVDB relay (`/v4/*`) and the AniList relay
(`graphql.anilist.co`, on the clients' door) — and, where an administrator chose it,
TMDB's pictures under `/tmdb-images/*`, on the interface's door.

[Pointing your stack at this server](integration.md#tmdb-clients) says how to
redirect a client and make it trust the certificate. This page says whose key the
services are asked with, what is written into their answers, what is taken out
of them, what answers when a service fails, how TMDB's pictures can come from
this server, how the relays answer from the catalogue, and how they run with no
service to ask.

The TMDB and TheTVDB relays read and do not write: a request that is not a `GET`
or a `HEAD` is refused with `403` whoever asks, TheTVDB's sign-in aside.

## Whose key the service is asked with

Which key asks TMDB or TheTVDB is a choice on **Opening & APIs › Whose key the
relays ask with**, one for each relay, written the moment it is made:

| Setting | Values | Default |
|---|---|---|
| `tmdb.relayCredential` | `server`, `client` | `server` |
| `tvdb.relayCredential` | `server`, `client` | `server` |

**`server`** is what the relays always did. The operator's key serves every client.

- *TMDB.* This server's key (`AMS_TMDB_API_KEY`) is used in place of whatever the
  client sent. A key issued here, given to the client as its TMDB key,
  authenticates here and never reaches TMDB. With no key of its own, the relay
  answers `503`.
- *TheTVDB.* A client signs in (`POST /v4/login`) with a key issued here and is
  answered that same key as its token; TheTVDB is asked with this server's own
  token (`AMS_TVDB_API_KEY`, `AMS_TVDB_PIN`). A client's own TheTVDB key, let
  through by address (`AMS_TVDB_AUTH=allowlist`), is signed in with at TheTVDB and
  its token travels as it came.

**`client`** hands each client's own key on, as it came, and never uses the
server's:

- *TMDB.* The client's own v3 `api_key` in the query, or its v4 read token in
  `Authorization`.
- *TheTVDB.* Every client signs in with its own TheTVDB key, handed on with its
  PIN alone, and its token travels as it came.

With `client`:

- **A key issued here is refused.** Wherever it is presented — in the query
  (`api_key`, `apikey`), in `Authorization` under any scheme and in any case, in
  `X-Api-Key`, or in a TheTVDB sign-in — the answer is `401` with
  `{"error": "own_key_required", "message": …}`, before the service is asked
  anything. It is never handed on beside a client's own token. A request with no
  key at all is passed on, and the service answers it as it answers any.
- **Nothing is kept for another client.** What a client's own key was answered is
  that client's: the relay's cache holds only what the server's key was answered,
  and a client's own request is never shared with another caller asking the same,
  nor answered with what was kept when the service fails.
- **The surface is guarded by address.** A key issued here being refused there,
  `AMS_TMDB_AUTH=apikey` or `AMS_TVDB_AUTH=apikey` is read as `allowlist` for that
  relay: the addresses listed on **Keys & network** guard it. `allowlist` and `open`
  stay what they are. The Opening & APIs page says so under the choice, and the
  relay's row, the configuration page and the dashboard show the policy that
  applies.
- **The locks are written in all the same.** The choice is about whose key asks,
  not about what is answered.

`AMS_TVDB_AUTH` keeps saying how the TheTVDB surface is guarded. Under `server`,
`apikey` has a key issued here sign in and `allowlist` lets a client's own key
travel too, with a key issued here still standing in; `server` is what both do, and
what every deployment starts on. `tvdb.relayCredential = client` refuses a key
issued here and guards the surface by address, whatever the variable says.

A TheTVDB sign-in names its key `apikey`, as TheTVDB documents it, or `apiKey`, as
Seerr writes it; one that names both is refused with `400`. A client's own key is
signed in with at TheTVDB as the key and its PIN alone: whatever else a client
writes beside them — Kodi's scraper adds its user's gender, year of birth and a
device id — stays here.

Which to choose: with `server`, the operator's key serves every client and the
operator answers to TMDB and TheTVDB for that use — their terms, their quotas. With
`client`, each client uses its own key and its own quota, and the relay only writes
the corrections in. A member's key is kept off every relay until **Members too** is
on, on the same page (`api.tmdbMembers`).

## What is written into the answers

Only what a person **locked** here, and only into fields the service's own
document carries; a field nobody locked is the service's.

A text — a title, an overview — is written as it is locked for the language the
client asked (TMDB's `language=`, `en-US` when none is; TheTVDB's language in the
path or in the translation):

- in the language the catalogue is stored in (`AMS_TMDB_LANGUAGE`, by its language
  whatever the region: `fr` and `fr-CA` are French), the text locked in that
  language, else the text locked in every language;
- in another language, only a text locked in that language itself. A text locked in
  every language — which is every lock made without a language, so every lock made
  before 0.8.0 — is the catalogue's own, and the service's document in another
  language keeps the service's text: a German Jellyseerr is still answered TMDB's own
  German.

A date, a runtime or a chosen picture is written into every document. TMDB's
homepage and the genres' names are written only for a client asking in the
catalogue's language, since TMDB names genres in the language asked; the genres keep
TMDB's own ids, and when a genre locked here is not among TMDB's for that title,
TMDB's are left as they are.

**TMDB** (`/3/*`):

| Path | Written |
|---|---|
| `/3/movie/{id}`, `/3/tv/{id}` | title, original title, overview, dates, status, runtime, chosen poster and background; the homepage and the genres as above |
| `/3/tv/{id}/season/{n}` | the season's name, overview, date and chosen poster; each episode's title, overview, date, runtime and still |
| `/3/tv/{id}/season/{n}/episode/{e}` | the episode's title, overview, date, runtime and still |
| `/3/search/{movie,tv,multi}`, `/3/trending/{movie,tv,all}/{window}`, `/3/discover/{movie,tv}` | each result the catalogue holds with a lock: title, original title, overview, date, poster, background. People are left alone |

A series' own document carries what a client asked with it, and each part takes
what the same path takes when it is asked alone: `season/{n}` the season's locks
and its episodes', `season/{n}/episode/{e}` the episode's, and `season/{n}/images`
loses the posters a person hid. This is how Kodi's TV scraper and Yamtrack read
seasons (`append_to_response=season/1,season/1/images,…`). What else is asked with
it — a season's or an episode's people, an episode's stills, ids, videos, where it
can be watched — is TMDB's, there as on its own.

`/3/movie/changes` and `/3/tv/changes` list, on their first page and after TMDB's
own, the TMDB ids of the works changed here in the window asked — from the start of
`start_date` to the end of `end_date`, the last day when no start is asked, fourteen
days at the most: a lock put on or lifted, something added or taken out by hand, a
refresh that changed a value. Each is written as TMDB lists one,
`{"id": …, "adult": …}`, none twice, a title for adults only for a caller shown them
by its key's or its address rule's policy (see [Adult titles](access.md#adult-titles)),
and `total_results` counts them. TMDB's page is kept a quarter of an hour and
the works changed here are laid on it at each answer, so a change shows at once: a
client that keeps itself in step by changes, as Yamtrack does, fetches a work
corrected here again without waiting for its own full refresh. When TMDB fails, the
feed answers with TMDB's failure, never with what was kept nor with this server's
changes alone: the client asks the same window again.

A regular episode is paired with the catalogue's by its numbers, a special by the
TMDB id the catalogue gave it, and neither when the catalogue knows it under another
TMDB id. Pictures are written by TMDB's own path, so only a picture TMDB has can be
named. TMDB's answers are kept a while and shared by every client asking with the
server's key; see
[TMDB clients](integration.md#tmdb-clients).

**TheTVDB** (`/v4/*`):

| Path | Written |
|---|---|
| `series/{id}`, `series/{id}/extended`, `movies/{id}[/extended]` | name, overview, year, dates, runtime, status, chosen poster. With `meta=translations`, every language's entry, and an entry for the catalogue's language and for each language a text was locked in alone where TheTVDB has none, as Jellyfin's plugin reads them; with `meta=episodes`, the episodes; the seasons of the aired order, with their locked titles |
| `series/{id}/translations/{lang}`, `movies/{id}/translations/{lang}` | name and overview, as locked for that language |
| `series/{id}/episodes/{order}[/{lang}]` | each episode's title, overview, date, runtime and still, told by its TheTVDB id in every order (`official`, `default`, `dvd`, `absolute`…), and by its numbers too in the aired order. This is what Seerr's TheTVDB option reads |
| `seasons/{id}`, `seasons/{id}/extended` | the season's locked title as its name, its chosen poster, its episodes |
| `episodes/{id}[/extended]`, `episodes/{id}/translations/{lang}` | the episode's title, overview, date, runtime and still, and its translations |
| `updates` | on the first page (`page=0`, or none), after TheTVDB's own records, an `update` record for each series and film of the catalogue that changed here since `since` — a lock set or lifted, something added or taken out by hand, a refresh that changed a value — by its TheTVDB id, under `entityType` `series` or `movies`, written as TheTVDB's own feed writes an update, without the merge's fields its swagger describes; none TheTVDB lists already, none for another `type`, for `action=delete` or on a later page; fourteen days back at the most. This is what Jellyfin's plugin syncs by |

A TheTVDB record names a work in its original language, which no client asks for by
name: its own `name` and `overview` take the lock as the catalogue holds the work,
whatever language that is in, and the translations it carries take each what was
locked for their language. `seasons/{id}/translations/{lang}` is not written: it
does not say whose season it is.

A series' episodes in an order the catalogue keeps and TheTVDB does not — a TMDB
group's, `tmdb-…`, one made here, `ams-…` — are answered here, as TheTVDB writes a
page of them, every episode on the first; so are the aired order's (`official`,
`default`) and the episodes a series' record carries with `meta=episodes`, while
an order is frozen as the aired numbering; and an order of TheTVDB's own it
answers with no episode — `altdvd`, `alttwo` (thetvdb/v4-api#340) — is filled with
what was read of it season by season. Those pages need no TheTVDB key of the
server's own: without one, a client signs in with a key issued here all the same
and reads them, `altdvd` and `alttwo` from what was read; whatever only TheTVDB can
answer is `503`. See [Orders](sonarr-radarr.md#orders).

**AniList** (`graphql.anilist.co`): the genres and pictures of each entry the
answer carries, and the title and description of the one that is the whole
work — not of an entry that is one of its seasons or cours, which keeps
AniList's name for it; its other names, less the titles hidden here; its
adult flag; its main studio — the studio AniList lists under the locked name put
first and made the one main studio, or written over the name of the first where
the client asked nothing else of it, never beside another studio's id. Where the
entry is one season or cour of a work, as the anime identifier list places it, what
was corrected here of when the work airs is written as it bears on that entry: a
schedule corrected on its episodes gives its first day, its status and its next
episode — counted from the entry's first — and once it has finished its last day
and nothing more to air; the work's own status, first and last day, locked, say
what they can of each entry, a film's day in cinemas its start and its end.
Nothing is written of an entry nobody corrected. AniList has no key to choose.

An AniList answer is kept an hour, and AniList's genre and tag lists, asked alone,
half a day. One to a query signed with a person's token, to a mutation, or about
somebody — their lists, their account, who they follow, what they liked, posted or
reviewed — is never kept, never shared with another caller and never answered
stale (see [TheTVDB and AniList clients](integration.md#thetvdb-and-anilist-clients)).

## What is taken out

A credit, a picture or an alternative title that a source gave and a person
[hid](editing.md#hiding-and-correcting-what-the-sources-gave) is taken out of the
lists the relays hand on, each told by what the service itself names it by:

| Relay | List | Told by |
|---|---|---|
| TMDB | `cast` and `crew` of `/credits`, a series' `/aggregate_credits` and of both asked with `append_to_response`; a series' `created_by` | the person's TMDB id and the kind of credit: the cast are actors; of the crew, a `Director` job is a director, a `Producer` job a producer, any job of the `Writing` department a writer, as the catalogue files them; a creator is a writer |
| TMDB | `posters`, `backdrops`, `logos` of `/images`, a work's or a season's, of `images` asked with it, and of `season/{n}/images` asked with a series | the path TMDB files the picture under |
| TMDB | `titles` (a film's) or `results` (a series') of `/alternative_titles`, and of `alternative_titles` asked with it | the text, case and blanks aside, and the country TMDB files it for |
| TheTVDB | `artworks` of a series' or a film's record, and a series' `/artworks`; a season's `artwork` | the picture's address |
| TheTVDB | `aliases` | the text, case and blanks aside, in whatever language |
| TheTVDB | `characters` of a series' or a film's record | the person's name, case and blanks aside, and the kind of credit TheTVDB gives |

What cannot be told apart safely is left as the service gives it, rather than
guessed at:

- a credit a source named by name alone — one of Skyhook's, Fan-Kai's or Radarr's
  service's, which give no TMDB id — is not looked for in TMDB's lists: TMDB names
  every person by an id, and a name could be somebody else's;
- TheTVDB's people share no id with TMDB's, so they are told by name: a namesake
  in the same role on the same work goes with the person hidden;
- a season's or an episode's people — TMDB's season credits, an episode's guest
  stars and crew, TheTVDB's episode characters — are not the work's credits, which
  are all a person can hide: they stay;
- the picture a document leads with (TMDB's `poster_path` and `backdrop_path`,
  TheTVDB's `image`) stays when it names a hidden picture, since another in its
  place would be a choice nobody made: choose the picture to lead with, and the
  relays write it;
- a credit that was corrected — its character, its place — is written into no
  relayed list: hiding is all the relays carry of a credit;
- a title TMDB lists for several countries is kept once by the catalogue, under the
  first; hidden, it goes from TMDB's list under that country alone.

## When a service fails

A relay keeps what TMDB, TheTVDB and AniList answered this server's own keys, and
that answer stands in when the service fails: no answer in time, a connection
refused, too many requests (`429`), an error of its own (`500`, `502`, `503`,
`504`); for AniList a `403` too, which is how it says its API is off; for TheTVDB,
a refusal to sign this server in. The client is answered the last good answer to
the same request, with an `Age` header that says how many seconds old it is, and
with the locks written in as they are into any other.

| Service | A kept answer stands in while it is under | Reference lists kept in the database too |
|---|---|---|
| TMDB | a week | `/3/configuration` and what is under it, `/3/genre/{movie,tv}/list`, `/3/certification/{movie,tv}/list`, `/3/watch/providers/regions` |
| TheTVDB | a week | `languages`, `countries`, `genres`, `content/ratings`, `entities`, `genders`, and the lists of types and statuses (`artwork/types`, `series/statuses`, `people/types`…) |
| AniList | a day | none: its terms want nothing stored |

Nothing else stands in:

- a refusal of the request itself — `400`, `401`, `404`, and TMDB's or TheTVDB's
  `403` — is handed on as it came;
- so is any failure of a feed of changes — TMDB's `/3/movie/changes`,
  `/3/tv/changes` and a work's own `…/changes`, TheTVDB's `/v4/updates`: a client
  that moves a cursor along one asks the same window again, rather than miss what
  changed while the service was down;
- what a client asked with its own key or token, what mints or reads a TMDB
  session, and an AniList query signed with a person's token, that changes
  something or is about somebody, is never kept: nothing stands in for it, and
  nothing it was answered stands in for anybody else.

The reference lists are what a client cannot start without. Each is kept in the
database too, written over each time the service answers it, and read when the
service fails and the memory holds nothing — after a restart, for instance. One
older than 180 days no longer stands in for a service that fails. It is kept all
the same: nothing deletes a reference list for its age, a database transfer
carries every one of them, and a relay that never asks its service answers with
the one kept, however old (see [Running offline](#running-offline)). The one
bound is a count: a relay keeps 512 lists at the most, far more than its clients
ask for, and past that the one answered longest ago goes first.

A reference list is filed in the database under its path and the language and
region the request names (`language`, `region`, `watch_region`), and under nothing
else: not the rest of the query, not the caller's headers. A request that adds
parameters of its own finds the row the others wrote, rather than making one. A
language or a region that is not written as one — empty, longer than sixteen
characters, anything but letters, digits, `-` and `_` — or that a request gives
twice, is still answered, and kept in the database under none. A relay keeps at
most 512 of them; past that, the oldest go first.

`relays.staleIfError`, on unless an administrator turns it off, decides all of
this: off, the service's failure is handed on as it came, and the reference lists,
still written, are not read. It is set on **Opening & APIs**, under *When a service
fails*, beside whose key the relays ask with; see
[Accounts and access](access.md#accounts-sign-ups-and-api-switches). What stood in
is counted in `ams_relay_stale_total`, by relay and by where it came from
(`memory`, `database`), and each is said in the log.

Requests asked the same at once share one exchange with the service, on each
instance, and the relays go through the door the server's own fetches from each
service take: as many calls at once between them — sixteen to TMDB, eight to
TheTVDB, four to AniList — and the same pause when the service answers `429`, or
`503` with a `Retry-After`, for as long as it asks, a minute at the most. A relay
never waits for that pause to end, nor longer than ten seconds for a place: it
answers with what it kept, or `429` with the seconds left in `Retry-After`. A
client's AniList query is never spaced out as the server's own fetches from AniList
are.

What a relay keeps in memory is filed under the path, the query and the headers it
hands on that may change the answer: `Accept` and `Accept-Language` for TMDB, and
for TheTVDB and AniList `Content-Type` too, which says how AniList reads a body.
Two callers who ask with other headers are two entries; none is answered what the
service said to the other.

A client's `If-None-Match` and `If-Modified-Since` reach the service only with a
request answered for that client alone, and handed back as the service wrote it: a
request kept or shared with others is asked without them, since a "not modified" is
one caller's answer. TheTVDB's sign-in goes through the same door as its reads:
while the door is closed, a client signing in with its own key is answered `429`
with `Retry-After`. A key issued here is answered here, door or no door.

## TMDB's pictures, from this server

Jellyfin, Kodi, Kometa and Emby build every TMDB picture's address from
`/3/configuration`: its `images.secure_base_url`, then a size and the picture's
path. **Opening & APIs** chooses that address, under *Where TMDB's clients fetch
the pictures* (`tmdb.images`):

| Value | `images.base_url` and `images.secure_base_url` |
|---|---|
| `tmdb` (default) | TMDB's own, as TMDB answers them |
| `server` | `{AMS_PUBLIC_URL}/tmdb-images/`, this server's gate |

`server` takes the media store (`AMS_MEDIA_STORAGE`, see
[Keeping the media](media.md)) and `AMS_PUBLIC_URL`; without either it reads as
`tmdb`, and the page says which is missing. The configuration is written as it is
served — fresh, kept, or standing in for TMDB — so a change shows at once; but
Kodi keeps the address it was given for a month, and the gate answers whatever the
setting says now. Seerr and Yamtrack have the reader's browser fetch TMDB's
pictures, at addresses of their own, and are not sent here.

The gate, `GET /tmdb-images/{size}/{file}`, is on the interface's door:

- a picture the media store keeps — TMDB's original, fetched for a work of the
  catalogue — is served from the store, whatever the size asked: this version makes
  no smaller copy of it for a TMDB client;
- a picture of another source, or one uploaded, that a document written here in
  TMDB's shape names by its key in the media store (see
  [Answering from the catalogue](#answering-from-the-catalogue)) is served from the
  store too, whatever the size asked, and never asked of TMDB; a key the store does
  not hold is `404`;
- any other is fetched from image.tmdb.org at the size asked and handed on as it
  comes, kept nowhere: `404` when TMDB has no such picture at that size, `502` when
  TMDB cannot be reached;
- only TMDB's sizes are taken — those its configuration lists, `original`, `w45`
  to `w1280` and `h632`, and the crops of its site (`w600_and_h900_bestv2`,
  `w300_and_h450_face`, `w1920_and_h800_multi_faces`…) — and only a picture's name
  as TMDB gives it, or a key of the media store, ending in `.jpg` or `.png`;
  anything else is `400`. Nothing but TMDB's pictures and the ones this server
  keeps can be had through it.

It is guarded as the TMDB relay is — `api.tmdb` off or `AMS_TMDB_PASSTHROUGH=false`
answer `503` there too — except that a key policy (`AMS_TMDB_AUTH=apikey`) reads as
`allowlist`: a picture's address carries no key. A client has to reach
`AMS_PUBLIC_URL` from an address on **Keys & network**, where one turned away is
listed among those who have called, with the button that allows it. An address the
gate lets in is not held to `AMS_RATE_LIMIT_PER_MINUTE` — a library's scan asks for
pictures in bursts — while one it turns away is counted as on any surface. A
picture is no call to TMDB's API: **Opening & APIs** does not count it among the
relay's calls, and the metrics file it under the `media` surface. Keep the gate to
the operator's own clients: the pictures are TMDB's and their owners'.

## Answering from the catalogue

The TMDB, TheTVDB and AniList relays can answer the works this catalogue holds
themselves, in their service's shape, without asking the service. **Opening & APIs**
chooses it relay by relay, with `tmdb.relayMode`, `tvdb.relayMode` and
`anilist.relayMode`:

| Value | A work held here | Anything else |
|---|---|---|
| `relay` (default) | the service's document, with the locks written in | the service's |
| `local-first` | this server's own document, in the service's shape | the service's |
| `local-only` | this server's own document, in the service's shape | answered here: the service is never asked (see [Running offline](#running-offline)) |

A work is held here when its id in the service's dialect names it, it is switched
on, and it is not for adults where the caller is not shown them: the policy of the
key or the address rule it came with decides, as it does for Sonarr and Radarr (see
[Adult titles](access.md#adult-titles)) — for a work's document, for the
catalogue's works in a search, and for the relations an AniList entry lists. Its
document is written from the catalogue — the merged values, the locks, the
translations held, without
what a person hid — then, for what the catalogue does not keep, from the service's
own document of the work as it was last fetched, and is empty or null, as the
service writes it, where neither says anything. Neither the service nor a key of
its own is needed: such a document is answered before any key is looked for, with
`Content-Type: application/json;charset=utf-8` and no `Age`, and counted under
`ams_relay_local_total{relay="tmdb"}` or `{relay="tvdb"}`. Everything else goes
through the relay as before. An AniList answer written here goes with
`Content-Type: application/json`, as AniList's do, and is counted under
`{relay="anilist"}`.

### TMDB's clients

- `/3/movie/{id}` and `/3/tv/{id}`, with `credits`, `aggregate_credits`, `images`,
  `videos`, `keywords`, `external_ids`, `release_dates`, `content_ratings`,
  `alternative_titles`, `translations`, `episode_groups`, `recommendations` and the
  older `releases`, `trailers` and `casts` appended, and each of them asked on its
  own. What belongs to another of TMDB's resources — where to watch, reviews,
  lists, works like this one — is asked of TMDB through the relay where TMDB knows
  the work, and is empty where it cannot be asked. More than twenty appended is
  TMDB's to refuse.
- A series' seasons and episodes (`/3/tv/{id}/season/{n}`, `…/episode/{e}`, and
  `season/{n}…` appended), in TMDB's own numbering: a series TheTVDB numbers
  otherwise is answered in the order kept of TMDB's numbering (`tmdb-aired`, see
  [Orders](sonarr-radarr.md#orders)), read from TMDB once where no refresh kept it
  yet; a work entered by hand in its own. A season or an episode goes to TMDB only
  when TMDB's numbering could not be read, or when the catalogue lacks it for a
  series TMDB knows.
- `/3/find/{id}` by an IMDb, TheTVDB, Wikidata or TVRage id; by TheTVDB's, the
  number Sonarr keeps a series under too. Where nothing is held under an IMDb,
  TheTVDB or Wikidata id itself, the work held under another id of the item
  Wikidata files it on, with `wikidata.enabled`: see
  [Wikidata's links](sources.md#wikidatas-links).
- `/3/collection/{id}`, with `images` and `translations` appended or asked on their
  own, for a collection the catalogue keeps, one of whose films it holds and answers
  under its TMDB id. A collection none of whose films is held here is TMDB's, kept
  or not.
- The first page of `/3/search/movie`, `/tv` and `/multi`: the works the catalogue
  finds by the term first — entered by hand and corrected ones among them — then
  TMDB's, none twice, `total_results` counting both. When TMDB fails and nothing
  kept stands in, the catalogue's works alone.

A work goes by TMDB's id; a Fan-Kai, or a work entered by hand that TMDB does not
list, by the number Sonarr or Radarr keeps it under. A series only TheTVDB lists
has no id in TMDB's dialect, and is not among the catalogue's search results.

The document is in the language asked (`language=`, TMDB's `en-US` when none is):
in the catalogue's own, the work as it is held; in another, what was locked in
that language, else the translation held, else what TMDB answers a language it has
nothing in — the original title, an empty overview, `Season 1`, `Episode 1`. A
text locked in every language is the catalogue's own text, as the relay writes it.
The companies, keywords, crew, videos and pictures are the catalogue's — the
pictures in every language held, `include_image_language` honoured — and a work
not refreshed since this version reads them from TMDB's document of it. A season's
and an episode's documents list each episode's guests, director and writers as
the catalogue keeps them; a season's regulars are not the catalogue's to say, and
its `credits` are empty. A picture
is named by TMDB's path; one of another source, or uploaded, only where TMDB's
clients are sent to this server for pictures (`tmdb.images = server`), by its key
in the media store, which the gate serves.

A series' `external_ids.tvdb_id` is the number Sonarr keeps it under — TheTVDB's
id, or one this server made for a series TMDB alone names, a Fan-Kai or a work
entered by hand — so that Seerr hands Sonarr a number Skyhook's dialect answers. In
either mode, the relay gives that number in place of a `tvdb_id` TMDB leaves null
for a series held here.

With `relay` too, a `/3/find` TMDB answers with no work at all is answered with the
work held here under the id asked, as `local-first` answers it — or, with
`wikidata.enabled`, the one held under another id of the item Wikidata files it on:
TMDB does not know every id a work carries, nor anything of a work it does not
list. The work goes by the id its clients know it by, whichever id led to it.

A collection is written over TMDB's own answer as the catalogue last kept it, its
keys as TMDB wrote them, with the catalogue's values laid on it: a film held is
written as its own document is, locks and translations included, and a film not
held as TMDB listed it. In another language than the catalogue's, the collection
goes by TMDB's translation of its name, else by its original name, with the
translated overview or none, and a film not held by its original title, with no
overview, as TMDB writes them. Its pictures are TMDB's lists as kept, narrowed by
`include_image_language`, else the poster and background kept; its translations
are TMDB's as kept, else the catalogue's. See [Collections](data.md#collections).

### TheTVDB's clients

A series or a film is answered here when the catalogue holds it under the id
asked: its TheTVDB id, or the number Sonarr keeps it under — TMDB's id plus
100 000 000 for a series only TMDB lists, Fankai's plus 200 000 000, the number
made of the catalogue's own id for a work entered by hand. Its record, extended or
short, with its translations or its episodes; its pictures; its text in one
language; a page of its episodes in any order it holds; its seasons and episodes,
by TheTVDB's ids or by the negative ids this server gives those TheTVDB has none
for: all are written here, in TheTVDB's shape.

For what the catalogue does not keep — the lists and tags, the pictures' ids, the
seasons of the other orders — TheTVDB's own record of the series as last fetched is
read; the companies, the pictures' sizes and scores and the
trailers are the catalogue's, a work not refreshed since this version reading them
from that record too. A record is in the work's own language, as TheTVDB writes
one; a document in a language says what the catalogue holds in it and nothing
else — an episode with no text in it has no name, as at TheTVDB. A text in a
language held nowhere here is TheTVDB's to answer, or its `404` for a work it does
not know; so is an order the catalogue holds none of, and everything that is not a
series, a film or one of their characters — a person, a list, a company.

A record's `characters` are the catalogue's characters first (see
[Characters](data.md#characters)): each written over TheTVDB's record of the part,
where the catalogue kept one, under the catalogue's name and picture for it,
`isFeatured` for a lead, the actor its credit names; else as a record made here,
under a negative id, played by its credit or voiced in the work's own language.
TheTVDB's other people follow — the crew, the guests, the parts beyond
`tvdb.castLimit` — then the credits added by hand. A character played by a credit somebody hid is left out, as
TheTVDB's record of the part is; a work that keeps no character yet lists TheTVDB's
as before. `characters/{id}` is one of them asked alone, by TheTVDB's id of the
part or by the negative id given here, written as TheTVDB writes a character asked
alone — the series or the film it is of as its name, picture and year, its lists as
lists — from the first work held that lists it and the caller may see. A TheTVDB
id held nowhere here is TheTVDB's to answer; a negative id held nowhere, or a
character played by a hidden credit, is a `404`.

An episode's extended record lists its own people as `characters`: its guests, its
director and its writers, as the catalogue credits them on the episode, each under a
negative id, with no id of TheTVDB's for the person — and its `productionCode`.

A search lists, on its first page, the series and films the catalogue finds by the
term before TheTVDB's own results, none twice, and counts them with TheTVDB's; when
TheTVDB fails, the catalogue's alone. A search by an id elsewhere
(`/search/remoteid/`, an IMDb or TMDB id) does the same, and lists, where nothing is
held under the id itself, the works held under another id of the item Wikidata
files it on, with `wikidata.enabled`. With `relay`, the pages of
the orders this server answers itself (see [What is written into the
answers](#what-is-written-into-the-answers)) are written as they always were.

### AniList's clients

A query is answered here when every field it asks at its root rests on entries this
server holds, and everything it asks of each can be written as AniList writes it:

- `Media` by AniList's id, or, beside `type: ANIME`, by MyAnimeList's;
- `Page` listing entries named by their ids — `id_in`, or `idMal_in` beside
  `type: ANIME` — narrowed by `type`, `format`, `status`, `season`, `seasonYear`,
  `genre`, `isAdult`, `countryOfOrigin`, their days, episodes and length, and sorted
  as AniList sorts, its members' trends and favourites aside; or listing such
  entries' episodes on their schedules (`airingSchedules` by `mediaId_in`);
- `GenreCollection`, AniList's nineteen genres.

An entry held here is a work, or one of its seasons or cours as the anime identifier
list places it on the work's episodes; a work entered by hand that AniList does not
name is held under the number its catalogue id makes, the one every other dialect
hands it; with `wikidata.enabled`, a work the catalogue ties to no AniList id is held
under the one Wikidata ties to it, where nothing makes that ambiguous. The query is
read as GraphQL reads it — variables and their defaults, fragments, aliases,
`@include` and `@skip`, `__typename` — and the entry is written from the catalogue:
its days, status, count, season, last and next episodes and schedule from its
episodes as served, corrections included; the work's English title and overview, pictures,
trailer and characters, with who voices them, for an entry that is the whole work;
then AniList's own document of the work's entry as last fetched — its romaji and
native titles, other names, tags, studios, score, count of members and relations —
and MyAnimeList's description of a season or cour. A character, a voice or an
episode on the schedule AniList's ids do not name here is given a number this server
makes, the same at every answer. What only AniList's members make — favourites,
trends, rankings, recommendations — is null or empty, and this server's own
popularity is never written as AniList's count.

Anything else goes to AniList whole, as the relay sends it: an entry held nowhere
here, one asked beside others that are not, a text searched for, a page of AniList's
whole catalogue or schedule, a mutation, anything of an account or of somebody, a
query signed with a person's own token, and anything only AniList can say — the id
of a tag or a studio the catalogue has not kept, a season's characters, the full
list of AniList's tags. A query about entries held here that asks for a field
AniList's schema does not have is refused here with `400`, in AniList's own words
and shape.

A query is answered here only while it stays within what a client sends: a request
of 64 KB at the most, fifty entries, thirty-two fragments spread sixteen deep, two
thousand argument values, an answer of 2 MB nested sixty-four deep. Anything longer,
deeper or wider goes to AniList whole, as does a query this server cannot read its
catalogue for. Works and relations for adults follow the key's or the address
rule's adult policy, as Sonarr's and Radarr's do.

The characters kept of an entry are the first page of AniList's list, twenty-five,
the leads first. Where AniList lists more, that page is all that is known of them:
a query asking for it as it was kept — its first page and no longer, sorted by role
first, as Jellyfin's `[ROLE, FAVOURITES_DESC]` is — is answered here, the order kept
standing for the one asked within a role; another page, a longer one, how many
there are (`pageInfo`), the characters of one role, and a list sorted otherwise
first or not at all go to AniList.

## Running offline

`local-only` is the mode of a server that must not, or cannot, ask a service: one
that runs with no way out, or that goes on answering its clients the day TMDB,
TheTVDB or AniList closes. The relay answers every request from this server alone.
It never calls the service — not for a work, a search, a list, a sign-in or a
picture — so the service's count of calls on **Opening & APIs** and
`ams_upstream_requests_total` stand still for it, and every answer is counted
under `ams_relay_local_total`. It is chosen relay by relay, like the other modes,
for the whole server, and takes effect at the next request.

| Asked | Answered |
|---|---|
| A work held here | As `local-first` answers it. What only the service holds of it — where to watch, reviews, similar works — is the empty document the service writes. |
| A work, a season, an episode, a person held nowhere here | The service's own "not found": TMDB's `404` with `status_code` 34, TheTVDB's `404` with `"status": "failure"`, AniList's `404` with `Not Found.` and the field null in `data`. |
| A search | The works the catalogue finds, in the service's shape, a page at a time; an empty page when nothing matches. By the letters of the text: nothing is looked up to forgive a misspelling. |
| A list | TMDB's `trending`, `popular`, `top_rated` and `discover` list the catalogue's works — the most popular first, the best rated, or as `discover` sorts them and of the year it asks. A `discover` narrowed by anything else, the lists by the day (`now_playing`, `on_the_air`…) and the searches of people, companies and keywords list nothing. An AniList page of ids lists the entries held; a season's chart, a filter on what only AniList keeps and a page of people list nothing. |
| A reference list | The one the service last answered through this relay, as the database keeps it, whatever its age; else one written here; else the smallest document of its shape (see below). |
| A feed of changes (`/3/*/changes`, `/v4/updates`) | The works changed here, and no other. |
| TheTVDB's sign-in | Answered here: the key comes back as the token. TheTVDB is not signed in to. |
| What belongs to an account | Refused here, never relayed: a TMDB session or account (`403`, `status_code` 3, as the v4 API already is), a TheTVDB user's pages (`403`), an AniList mutation or a query about somebody (`403`, in AniList's `errors`). The message names this server and the setting. |
| A write | Refused, as it is in every mode. |

The reference lists written here are TMDB's `configuration` — where its pictures
are served and at which sizes — and its genres of films and series, in English or
French; TheTVDB's genres and the statuses of a series; and AniList's genres. The
others are empty where the relay never kept the service's own: TMDB's countries,
jobs, languages, primary translations and time zones (`[]`), its certifications
(`{"certifications": {}}`) and its watch providers (`{"results": []}`);
TheTVDB's languages, countries, content ratings, the statuses of a film, and the
types of its artworks, companies, people, seasons and sources
(`{"status": "success", "data": []}`); AniList's tags (`[]`). A relay that ran
as `relay` or `local-first` with the server's own key before it was cut off has
kept the lists its clients asked for, and goes on answering them whatever their
age: a kept list is replaced when its service answers it again, and never
deleted because it is old. The 180 days above bound what stands in for a service
that fails under `relay` and `local-first`, not what `local-only` answers with.

Some things differ by relay:

- **TMDB.** No key of TMDB's is needed or read: a key issued here is as good as
  any, whatever `tmdb.relayCredential` says. A series is numbered as TMDB numbers
  it where a `local-first` answer kept that numbering, and as the catalogue numbers
  it otherwise. More than twenty documents appended to one is TMDB's own `400`.
- **TMDB's pictures.** `/tmdb-images/` follows `tmdb.relayMode`: it serves the
  pictures the media store keeps, and answers `404` for any other, without asking
  image.tmdb.org. A `configuration` written here still names image.tmdb.org
  unless `tmdb.images` is `server` (see
  [TMDB's pictures, from this server](#tmdbs-pictures-from-this-server)).
- **TheTVDB.** Whose key the relay asks with is judged first, as ever: with
  `client`, a key issued here is still refused by name, and any other signs in
  here; under a key policy, only a key issued here signs in. An order of
  TheTVDB's a held series has no episodes in is an empty page.
- **AniList.** A token of somebody's own goes nowhere: the query is answered as
  anybody's. `Media(search: …)` and `Page { media(search: …) }` are answered from
  the catalogue's own search. What only AniList or an account could say of an
  entry is answered around, and never with a `null` where AniList's schema
  declares none (`Int!`, `Boolean!`), which a typed client would fail its whole
  lookup on:
  - what an account holds — `isFavourite` on an entry, a character, a person or
    a studio — is `false`, as AniList answers anybody who is not signed in; so is
    `isFavouriteBlocked`, a block AniList's moderators put on very few entries
    and which this server does not keep;
  - a tag or a studio is listed with AniList's `id` for it, and a studio with
    `isAnimationStudio`, as each refresh from AniList keeps them. One kept
    without — by a refresh made before 0.14.0, or a studio known by its name
    alone, from MyAnimeList or a lock — is left out of a list that asks for the
    missing value, rather than listed with a `null` in it; a list that asks only
    for names holds them all. A refresh from AniList fills the ids in;
  - what AniList's schema lets be null and only AniList keeps — `modNotes`, a
    character's other entries, a page count of characters cut at twenty-five —
    is `null`.

  A query past what one answer holds here — 64 KB, fifty
  entries, two lists on one page — is refused with `400` or `413`, and one this
  server cannot read its catalogue for with `500`, each in AniList's shape.

`relays.staleIfError` changes nothing here: nothing is fetched, so nothing fails
and nothing stands in.

The mode is about the relays, not about the server's own sources. Its refreshes
go on asking TMDB, TheTVDB, AniList and the others as their own switches say —
`refresh.enabled` for the refreshes as a whole, `anilist.enabled`,
`mal.enabled`, `tvmaze.enabled` and their like for one source (see
[The sources](sources.md)): switch those off as well for a server that must ask
nobody, and the catalogue stays as it was last written.

## Answers worth knowing

| Answer | When |
|---|---|
| `200` with `Age` | The service failed, and what was kept answered instead (see [When a service fails](#when-a-service-fails)). |
| `400` | A TheTVDB sign-in that is none — no key, or a key named both `apikey` and `apiKey` — or, under `/tmdb-images/`, a size or a name that is not TMDB's; or, with `tvdb.relayMode = local-first`, a page of a held series' episodes narrowed to a number with no season (`episodeNumber` without `season`), refused as TheTVDB refuses it; or, with `anilist.relayMode = local-first`, a query about entries held here that asks for what AniList's schema does not have, refused as AniList refuses it. |
| `401`, `own_key_required` | With `client`, a key issued here was presented. |
| `403`, in the service's shape | With `local-only`, what belongs to an account: a TMDB session (`status_code` 3), an AniList mutation or a query about somebody (`errors`, `status` 403). See [Running offline](#running-offline). |
| `404`, in the service's shape | The service's own; or, with `local-only`, anything held nowhere here — and under `/tmdb-images/`, a picture the media store does not keep. |
| `401` | Under a key policy, no key this server takes was presented. |
| `403` | A member's key while **Members too** is off (`relay_not_for_members`), or a write, or TheTVDB's operator account asked for with a key issued here. |
| `403`, `status_code` 3 | A path of TMDB's v4 API other than a public list (`/4/list/{id}`): an account's lists, ratings or watchlist, TMDB's sign-in. In TMDB's own shape (`success`, `status_code`, `status_message`), the message naming this server, its version and `AMS_PUBLIC_URL`. Radarr's *TMDb User* import list asks for these and imports nothing: nothing is made up in an account's place, since an empty list would read as one emptied. |
| `429` with `Retry-After` | The service answered `429` itself, or asked to be left alone a moment ago (a `429`, or a `503` with `Retry-After`), or every call this server makes to it at once is under way — and nothing was kept to answer with. The same status, with `RateLimit` fields, when the caller's address spent its `AMS_RATE_LIMIT_PER_MINUTE`. |
| `502` | The service could not be reached or said nothing in time, and nothing was kept to answer with. |
| `503` | The relay is switched off — `api.tmdb`, `api.tvdb`, `api.anilist`, or `AMS_TMDB_PASSTHROUGH` and its like at start, the TMDB one answering `503` to `/tmdb-images/` too — or with `server` this server holds no key of its own to stand in with: for TheTVDB, for a document it does not answer itself. Also TheTVDB's relay for a minute or more after TheTVDB refused to sign this server in, when nothing was kept. |
| `508` | The relay was asked by an instance of this server: the service's name resolves back here. Set `AMS_TMDB_UPSTREAM` or `AMS_TVDB_UPSTREAM`; see [If you redirect at the resolver](integration.md#if-you-redirect-at-the-resolver). |
