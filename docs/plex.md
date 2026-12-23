# Plex

Plex Media Server 1.43 and later can take a library's metadata from a *custom
metadata provider*: an HTTP API that Plex is given by its address. This server
is one. Plex asks it what each file it scanned is, then for the whole of what
it matched — a film; a series with its seasons and its episodes — and shows
what the catalogue holds: its titles, its summaries, its chosen posters, and
every correction locked here.

The provider is at `/plex` on the interface's door (`AMS_BIND_ADDRESS`). It is
not on the clients' door (`AMS_CLIENTS_BIND`): Plex is given an address to call,
and no name is compiled into it for the door to answer under.

Plex Media Server is a client of this server and never one of its sources: nothing
is ever asked of it. One thing can be asked of Plex's online service, once switched
on and with your own Plex account token:
[the theme music of the series](sources.md#plexs-theme-library). Two other routes
reach Plex as well, and this page says when to take them instead:
[the `.nfo` export and Kometa's metadata file](exports.md).

## Adding the provider to Plex

1. In the administration, open **Keys & network** (`/admin/clients`). Its
   **Plex** panel shows the address to give Plex — `/plex` after `AMS_PUBLIC_URL`
   when that is set, otherwise after the address the page was opened at — with a
   copy button. Set `AMS_PUBLIC_URL` to the address your Plex server reaches this
   server at, when that is not the one your browser uses.
2. Allow Plex's address. Plex sends no credential to a provider, so it is let
   in by the address it calls from, as Sonarr and Radarr are: add the address of
   your Plex Media Server — `192.168.1.20`, or its container network, such as
   `172.18.0.0/16` — under **Allowed addresses**, on the same page, just below
   the panel. A Plex that was refused is listed under **Who has been calling**,
   with a button that allows it. Behind a reverse proxy, name the proxy in
   `AMS_TRUSTED_PROXIES`, as
   [for Sonarr and Radarr](integration.md#5-allow-the-clients-through).
3. In Plex, under **Settings › Metadata Agents**, add a provider with that
   address, make an agent with it as the primary provider, and choose that agent
   in a library's advanced settings.

The list of allowed addresses is one list, shared by every route that is guarded
by address: an address allowed for Plex may call Sonarr's and Radarr's routes too.

The panel's switch is the setting `api.plex`, on by default. Off, the provider
answers `503` with the code `surface_disabled` to everything Plex asks, which
Plex takes for "try again later". The **Opening & APIs** page lists the provider
with what it asks for and how many calls it has answered and refused since the
start; `ams_http_requests_total` counts it under `surface="plex"`.

## Keeping it on your network

Plex cannot yet prove who it is to a provider, so whatever the list of allowed
addresses lets in can read the catalogue through `/plex`. Do not publish the path
beyond your local network: put only your Plex server's address on the list, and
keep a reverse proxy from forwarding `/plex` to the internet. A Plex elsewhere —
on another network, or behind an address that changes — is given a key instead
([below](#a-key-in-the-address)).

`AMS_PLEX_AUTH` sets what the provider asks for, as `AMS_ARR_AUTH` does for
Sonarr's and Radarr's routes:

| Value | Meaning |
|---|---|
| `allowlist` (default) | The caller's address must be on the list of allowed addresses. An address with a key in it, `/plex/<key>`, is refused with `403` and the code `plex_key_unused`. |
| `open` | Anything that reaches the address is answered, an address with a key in it too. The panel says so. |
| `apikey` | A key issued here is asked for, carried in the address Plex is given: `/plex/<key>`. |

`AMS_AUTH_DISABLED=true` opens every surface, this one included. The provider is
rate limited like the others (`AMS_RATE_LIMIT_PER_MINUTE`, per address); a
refusal says when to come back in `Retry-After`.

## A key in the address

Plex sends no credential to a provider and keeps no query string, but it calls
the paths of the manifest under whatever address it was given. With
`AMS_PLEX_AUTH=apikey`, that address carries a key issued here:

```
https://ams.example.org/plex/ams_…
```

and Plex calls `/plex/ams_…/library/metadata/…` under it. The key is checked as
any key is — enabled, not expired, its owner active — and Plex is answered from
wherever it calls: no address of it has to be on the list. The settings a key can
carry apply to Plex as to any client, its language and its country among them.

1. In **Keys & network**, the **Plex** panel shows the address with `<key>` in it
   and a button, **Make a key for Plex**: it makes a key that only reads, named
   Plex, and shows the whole address once — only a hash of the key is kept, so
   copy it then. A read-only key of your own can go in place of `<key>` instead.
2. Give Plex that address, as in [step 3 above](#adding-the-provider-to-plex).
3. To shut Plex out, revoke the key in the list on the same page.

A Plex that already has the provider — added at `/plex`, or with a key since
revoked — is given the new address in place: Plex refuses to remove a provider an
agent uses, but its API changes the address,
`PUT /media/providers/metadata/{id}?uri=<the new address>` (the provider's id is in
`GET /media/providers/metadata`). Then restart Plex Media Server: until it is
restarted, its agents keep calling the address the provider had when Plex started,
and a refresh there is refused.

`/plex` with no key is refused (`401`), and a key in a header (`X-Api-Key`) is
still taken, for a caller that can send one. Logs never hold the key: the
server writes the path as `/plex/***/…`. Plex does not do as much — it keeps the
address in its database and may write it in its own logs — so keep the key for
Plex alone, and give Plex an `https` address when it reaches this server across a
network you do not trust.

## What is served

| Plex asks | Route | Answer |
|---|---|---|
| The manifest | `GET /plex` | The identifier `tv.plex.agents.custom.arrmetadataserver`; films (1), series (2), seasons (3) and episodes (4); the `metadata` and `match` features. |
| A match | `POST /plex/library/metadata/matches` | The best match, or with `manual` every likely one, best first. The body is JSON, sent as `application/json`: any other type is refused with `415`. |
| An item | `GET /plex/library/metadata/{ratingKey}` | A film, a series, a season or an episode. With `includeChildren=1`, a series' seasons or a season's episodes come with it. |
| Its children | `GET /plex/library/metadata/{ratingKey}/children` | A series' seasons, or a season's episodes, a page at a time. |
| Its grandchildren | `GET /plex/library/metadata/{ratingKey}/grandchildren` | A series' episodes, every season's, a page at a time. |
| Its pictures | `GET /plex/library/metadata/{ratingKey}/images` | Posters (`coverPoster`), backgrounds (`background`), logos (`clearLogo`) — the one the work leads with first — an episode's still (`snapshot`), and the square cut from the background the work leads with (`backgroundSquare`) when this server keeps it. |

All of it is in the OpenAPI document under *Plex provider*.

An item carries its poster as `thumb` and as an `Image` of type `coverPoster`, its
background as `art` and `background`, its logo as `clearLogo` and an episode's still as
`snapshot`: the one the work leads with, as Plex keeps one of each. A background this
server keeps is also cut into a square from its middle, 1080 pixels a side, and given as
`backgroundSquare`, which the square tiles of Plex's newer apps show; Kodi, Jellyfin and
Emby have no square picture, and are given none. Banners, clear art, landscapes, key art
and disc art have no word in Plex, and are not sent. Plex is given the pictures as they
were fetched, JPEG and PNG, never the WebP copies this server's own pages are given.

A work's cast, director, producers and writers are its credits. An episode's are its
own: its guests as `Role`, then its director and its writers — a guest is no part of the
series' cast, and which of the regulars are in an episode is nobody's record here.

### Rating keys

A rating key names a work by the identifier it is best known by, so that it
survives the work being fetched again, or a new database: a film by TMDB's id,
then IMDb's; a series by TheTVDB's, then TMDB's, then Fankai's; either by the
catalogue's own id when it has none of those, as an entry made by hand may (see
[A work entered by hand](#a-work-entered-by-hand)).

```
movie-tmdb-603                  show-tvdb-81189
season-tvdb-81189-s1            episode-tvdb-81189-s1e3
season-tvdb-81189-s1-dvd        movie-id-…   (an entry made by hand)
season-tvdb-73244-s3-tmdb_5acf93e60e0a26346d0000ce
episode-tvdb-73244-s0e2-ams_my_dvd_order
```

A season or an episode of another order ends with the order's key (`-dvd`), its
hyphens written as underscores: a TMDB group's (`tmdb-5acf…`) and an order made
here (`ams-my-dvd-order`) have some, and a key is read from its right.
The GUID Plex keeps is `tv.plex.agents.custom.arrmetadataserver://{type}/{ratingKey}`.

### Paging

`/children` and `/grandchildren` read `X-Plex-Container-Start`, counted from 1
(a `0` is taken for the first item), and `X-Plex-Container-Size`, 20 when left
out and 5000 at the most, as headers or as query parameters.

## How a file is matched

A file Plex scanned is matched by an id Plex gives first: this provider's own
GUID, or an IMDb, TMDB or TheTVDB id — the `com.plexapp.agents.imdb://…`,
`…themoviedb://…` and `…thetvdb://…` GUIDs of the old agents among them. Then by an
id [its folder or its file is named with](#an-id-in-a-name). At most ten ids are
tried, each once. Then by title and year:

1. among the works the catalogue holds, one named exactly so, in any language it
   is held in, case and accents aside, from a year either side of Plex's;
2. otherwise through the search that Sonarr's and Radarr's lookups use, which asks
   TMDB and the other sources.

A match by title fetches and keeps nothing: only the work Plex then asks for by
its rating key is fetched and kept, as one that Sonarr asks for is. A match by an
id does reach the work that id names, fetched and kept — but for one for adults,
which is neither kept nor given to a caller who may not see them.

*Fix Match* lists the work an id names first, then those of the title.

A season is matched by its series and its number; an episode by its series and
its season and number, or by the day it aired. Plex mostly says which series by
its id. Where it gives a name alone, the season goes to the one series that goes
by that very name, in any language: never to one that resembles it, and to none
when two series share the name and no year tells them apart — the year written
after the name, or in the series' folder, `Battlestar Galactica (2003)`. One left
unmatched shows in Plex; one given to another series would not.

### An id in a name

Plex reads the ids written in a folder's or a file's name for its own agents
alone, and gives another provider the path: they are read here.

```
TV/The Office {tvdb-78107}/Season 01/The Office - S01E01.mkv
Films/Solaris {tmdb-593}/Solaris.mkv
```

`{tvdb-…}`, `{tmdb-…}` and `{imdb-tt…}`, in braces or in square brackets, in any
case, and `[tvdbid-…]` or `[tvdbid=…]` as other media servers write them. For a
film, TMDB's id or IMDb's, the file's own name read before its folders'; for a
series, a season or an episode, any of the three, in the folders' names alone: an id
in an episode's file is the episode's. An id that names nothing leaves the match to
the title. An item Plex has matched already keeps its match, whatever its folder is
named since: *Fix Match* lists the work the id names first.

### A work entered by hand

A work [entered by hand](editing.md#entering-a-work-by-hand) is matched by its
title and year like any work the catalogue holds and, given none of the ids a
[rating key](#rating-keys) is made of, keyed by the catalogue's own id:
`show-id-01a17789-…`, `movie-id-…`, and its seasons' and episodes' keys after
it. Plex Media Server takes them like any other — on 1.43.5, matched when the
library is scanned and through *Fix Match*, with its record, its seasons and
episodes and its pictures. Its `Guid` lists the ids it does have elsewhere, and
nothing when it has none.

With nothing to map it by, Plex's own provider cannot know it. An agent that
lists *Plex Series* or *Plex Movie* beside this provider — Plex suggests it for
the cast — has Plex look such a work up in its own catalogue by title and year
alone, and take what it finds: in one test a series entered by hand came back as
a talk show of a title close to its own, whose cast, studio, country, poster and
background were laid over it — and its title too, with Plex's provider listed
first. The item is linked to the work guessed, and an app that follows the link
asks Plex Media Server for a work its library does not hold: its log then says
`Invalid library metadata ID <24 hexadecimal digits> passed.`, the id being
Plex's own for the guess, never one this server hands out. Nothing in this
server's answer stops the guess — Plex maps
another provider's work by IMDb's, TMDB's and TheTVDB's ids alone, and a work
entered by hand has none of them to give.

So give the work the ids it has elsewhere when it has some, and Plex's provider
is given that very work; or keep Plex's own provider out of the agent of a
library that holds works entered by hand. Once it is out, a refresh of the item
in Plex puts this provider's record back.

## What Plex is given

- **Language.** `X-Plex-Language` (a header, else a query parameter), then the
  caller's `tmdb.language` — set on the allowlist rule Plex comes in by, or on the
  server — then English, then the text as it is stored: the chain Sonarr v5 is
  answered by. What names no language is taken for none asked. A title, an
  overview or a tagline locked for one language alone is what Plex is given when
  it asks in that language; see [Editing](editing.md#locking-a-text-for-one-language).
  A season's title and synopsis are in that language where TMDB gave them in it
  or somebody wrote them for it, else as stored.
  A season or an episode nobody named is called *Season 2*, *Saison 2*,
  *Staffel 2* — in French, German, Spanish, Italian, Portuguese or Dutch, else in
  English. The tagline is held in the language the catalogue is stored in alone,
  so it is given only to a Plex that asks in that language.
- **Country.** `X-Plex-Country`, else `tmdb.watchRegion` as set for the caller,
  picks the rating — `PG-13` for the United States, `fr/12` for another country,
  as Plex writes them — and a film's release day: in cinemas, else online, else on
  disc, in that country. A date fixed by hand is the film's in every country. See
  [Data](data.md#release-dates-and-certifications-by-country).
- **Episode orders.** A series offers the orders the catalogue keeps for it
  (`SeasonType`), as Sonarr v5 is offered them: the aired one (`official`), then
  each order TheTVDB keeps for it — `dvd`, `absolute`, `alternate`, `regional`,
  `altdvd`, `alttwo` — each TMDB episode group (`tmdb-` and the group's id) and
  each order made here (`ams-` and its name). Each comes with its `source`
  (`tvdb`, `tmdb`, `local`), a short `tag` and its name as `title`: the series'
  own for one of TheTVDB's ("Superfan Order"), the group's on TMDB. It is laid
  out in the one Plex asks for with `episodeOrder`, the episodes an order carries
  as its own — an extended cut, a DVD's hour-long cut of two aired parts — among
  them; an order the series does not have gives no season at all. Two orders of
  one name are told apart by the source of the one not numbering the series,
  "Superfan Order (TMDB)". A TMDB group is read from TMDB by the refresh that
  lists it, or the first time it is asked for when that refresh could not read it.
  With no order named, the
  series is laid out as it aired, or in the order frozen as its aired numbering
  when one is. See [Orders](sonarr-radarr.md#orders).
- **Pictures** are given as absolute addresses, since Plex fetches every picture
  itself: a picture this server keeps is under `AMS_PUBLIC_URL`, or under the host
  Plex called when that is unset.
- **Theme music**, for a series that has one: a Fan-Kai's, an anime's opening —
  with [AnimeThemes](sources.md#animethemes) switched on — the theme Plex's own
  library has for it — with [Plex's theme library](sources.md#plexs-theme-library)
  switched on — or the file or the address somebody gave the work on its page.
  Plex fetches it and keeps it, an MP3 or the Ogg file an opening is. Plex's own
  agent has a theme for most well-known series, from a library whose addresses
  Plex signs for whoever holds a Plex account: without that source switched on, a
  series matched by this provider that has no theme here loses the one it had.
  Plex's theme library needs [the media store](media.md) switched on: an address
  Plex signs expires, so the file is fetched once and kept here. Plex is sent the
  copy or nothing: a theme of that library the store does not hold is left out,
  its address answering Plex 403 as it answers anybody. A series Plex has this
  server fetch for the first time waits five seconds on that library at the
  most, and is given its theme at its next refresh when that was not enough.
- **Ratings** are IMDb's and TMDB's. Rotten Tomatoes' are not sent: Plex takes
  them as fresh or rotten only.

## Moving a library that is already there

A library made with Plex's own agent can be given this one: in its advanced
settings, choose the agent, then **Refresh all metadata**. Plex matches every
series and film again, by its title and year or the id in its folder's name, and
keeps what is its own: on 1.43.6, what was watched, a rating given, a collection, a
title edited, a poster chosen, and the day a film or an episode was added. A series'
own day may move, Plex working it out anew. A series without a theme here loses the
one it had (above): with [Plex's theme library](sources.md#plexs-theme-library)
switched on, and the series refreshed once before the library is moved, a series
Plex has a theme for is given the same one here.

An episode this catalogue does not number as Plex did is left as it was. Back up
Plex's database first, and try it on a library of a few items.

## Telling Plex of a change

Plex asks the provider when it scans a file, at its own refresh every few days,
and when somebody presses **Refresh Metadata**. A correction made here in between
is not shown until then, unless Plex is told.

Open **Sonarr, Radarr & Plex** in the administration (`/admin/arr`) and fill the
**Plex** panel:

- **Address.** Where this server reaches the Plex Media Server:
  `http://plex:32400` on a shared Docker network, `http://192.168.1.20:32400` on
  the LAN, or its `https://…plex.direct:32400` name. It is checked and reached as
  [Sonarr's and Radarr's](sonarr-radarr.md#connecting-your-sonarr-and-radarr) are.
- **Token.** The server's `X-Plex-Token`: in Plex Web, an item's **⋯ › Get Info ›
  View XML** opens an address that ends with it. It is written once, never shown
  again, kept out of the log, and sent in a header to the address it was given
  with and to no other.

**Test** asks Plex who it is and lists the libraries whose agent is this
provider: those, and no other, are the ones a change is told to. With none, there
is nothing to tell yet.

With **Tell them of a change** on (`arr.pushRefresh`), the changes that are told
to Sonarr and Radarr — a lock, an edit, a sync, a refresh that changed what is
served, [gathered over ten seconds](sonarr-radarr.md#telling-them-of-a-change) —
are told to Plex too. The series or the film is looked for in each library of its
kind that takes its metadata here, under the [rating key](#rating-keys) it has
today and under those it may have been matched with earlier, and each item found
is asked to refresh. Plex then calls the provider again for the item and all that
is under it: a change to a season or an episode refreshes its series. A work
Plex does not hold is noted as *Not held there*, and nothing is sent. A
[merge](sonarr-radarr.md#after-a-merge) of two records, or its undo, is told at
once, under the rating keys Plex matched each of the two by.

Plex is asked four things, and nothing else:

| Call | Why |
|---|---|
| `GET /identity` | The test: who answers, in which version. |
| `GET /library/sections` | Its libraries, and the agent of each. |
| `GET /library/sections/{key}/all?guid=…` | The item a work is filed under, in one library. |
| `PUT /library/metadata/{ratingKey}/refresh` | That item, asked to refresh. |

No library is scanned, nothing is matched or unmatched, edited or deleted, and a
refresh is never forced: what was edited or chosen in Plex stays.

A Plex that does not answer is asked once: the first work is written down as
failed, the others wait for the next pass — for Plex alone, Sonarr and Radarr
having been told. A token Plex refuses is said for each work, in **Told lately**
and in the log, and nothing waits. Neither holds up the edit that was made here.
What Plex answers is written there without the token, struck out before the
answer is cut down to a line.

## When Plex cannot add it

From the machine Plex runs on, `GET /plex` at the address the panel gave answers the
manifest. If it does not:

| Answer | Why |
|---|---|
| `403` | The address Plex calls from is not on the list of allowed addresses, or it comes through a proxy that is not in `AMS_TRUSTED_PROXIES`. The server's log names which. |
| `503` | The provider is switched off (`api.plex`). |
| `429` | The per-address rate limit was reached; `Retry-After` says when to come back. |
| nothing | The address does not reach the interface's door: check `AMS_PUBLIC_URL`, the port and any firewall. |

## Which route to take

| | Plex provider | `.nfo` export | Kometa metadata file |
|---|---|---|---|
| What reaches Plex | the whole catalogue, live | the whole catalogue, as files | only what was locked |
| When | whenever Plex asks, and at once when [told of a change](#telling-plex-of-a-change) | as of the last export | at each Kometa run |
| Needs | Plex 1.43 or later, able to call this server | files beside the media | Kometa |

Use the provider for a Plex that can call this server. Use the `.nfo` export for
Kodi and Jellyfin, or for a Plex that must not call it. Use Kometa's file when
Plex keeps its own agent and only your corrections are to be laid over what it
found.

## Settings and variables

| Name | Default | What it does |
|---|---|---|
| `api.plex` | `true` | Answers Plex. Off, every call gets a `503`. A setting, switched on **Keys & network** and on **Opening & APIs**. |
| `AMS_PLEX_AUTH` | `allowlist` | What the provider asks for: `allowlist`, `open` or `apikey` — a key in the address Plex is given, `/plex/<key>`. Read at start. |
| `tmdb.language` | the server's | The language Plex is answered in when it asks in none the work is named in; per key or per allowlist rule. |
| `tmdb.watchRegion` | the language's country | The country of the rating and of the release day when Plex names none; per key or per allowlist rule. |
| `AMS_PUBLIC_URL` | unset | What pictures and the panel's address are given under. |
| `arr.plexUrl`, `arr.plexToken` | unset | Where this server reaches Plex, and its token, to [tell it of a change](#telling-plex-of-a-change). Set on the **Sonarr, Radarr & Plex** page. |

[`scripts/e2e-stack.sh`](../scripts/e2e-stack.sh) runs a real Plex Media Server
against this one, has it add the provider and make an agent of it, and scans a
film and a series; [Pointing your stack at this server](integration.md#verified-against)
lists what was checked.
