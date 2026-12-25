# Data: releases by country, ratings and what a work carries

The sources give a work more than a title and a release date: the days it came out in
each country, the rating it carries there, the line it was sold on, every country and
company that made it, the people who wrote it, the characters in it, the collection it
belongs to, its Wikidata item. This page says what is kept of it, where it is shown, and
what it changes in the answers.
[Where the data comes from](sources.md) says which
source brings what, and in which order the sources are merged.

A work takes the data on this page at its next refresh; **Refresh everything**, on the Jobs
page, fills them all at once.

## Release dates and certifications by country

Every work keeps, country by country, what its sources say of it there:

- for a **film**, each release TMDB lists — a premiere, a limited run, cinemas, digital,
  disc, television — with its day, its rating and TMDB's note (a festival, a service, a
  re-release);
- for a **series**, every rating TMDB and TheTVDB give it, where only one of each was
  kept before;
- Radarr's own service gives a film every country's certification as well.

Per country, the releases come whole from the first source that lists any for that country,
in the order the sources are merged: two sources' days for one country cannot be told apart
from two releases. A later source's rating fills a country the first gave days without one.
A rating from Radarr's service is filed under the United States when it has one there.

The native API gives them on a work as `releases`, each with:

| Field | Meaning |
|---|---|
| `country` | ISO 3166-1 alpha-2, upper case: `FR`, `US` |
| `releaseType` | `premiere`, `limited`, `theatrical`, `digital`, `physical` or `tv`. Absent for a rating given on its own, as a series' are |
| `date` | the day, `YYYY-MM-DD` |
| `certification` | the rating there: `TP`, `PG-13`, `12A` |
| `note` | what TMDB notes beside it |
| `source` | `tmdb`, `tvdb` or `radarr` |

The work's own `contentRating` and `contentRatingCountry` stay one rating, the United
States' where there is one, as Sonarr and an NFO's `<mpaa>` read it. A film's first day in a
country is the earliest of its days there: in cinemas (a limited run counts, a premiere does
not), online, or on disc.

**What reads them.**

- **Radarr** is sent every country's certification (`Certifications`), in the order of their
  codes, and takes the one of the country it is set to, as it does from `api.radarr.video`. A
  rating locked in the editor is the one sent for its country.
- **The site** dates and rates a work for its reader. The plate shows the rating of the
  reader's country, and a panel — *Releases* for a film, *Certifications* for a series — lists
  that country's days and rating, every other country a press away. Where the reader's country
  has none, the record's own rating is shown with the country it is of.
- **Plex** is given the rating and the release day of the country it names
  (`X-Plex-Country`). See [Plex](plex.md#what-plex-is-given).
- **The schedule** places a film on the day it comes out in the reader's country, below.

**The reader's country** is the one picked under *Where to watch* on a work's page, else the
setting `tmdb.watchRegion` as it stands for them — on the server, on their key or on the rule
of the address they call from — else the country of their language (`fr-FR` is `FR`). It is
what `GET /api/v1/auth/me` says as `region`.

The setting has a value from the first start, taken from the server's language: `US` on a server
left in English. Nobody chose that one, and `GET /api/v1/auth/me` says so (`regionChosen` is
`false`): the site then goes by the language its reader has chosen, where it names a country.
Read in French, it is `FR`, or the country the browser names beside it (`fr-CA` is `CA`); read in
English, which is no one country's, it stays the server's. A country set for a key or an address,
or changed on the server, always stands. Any other client is answered for `region` as given.

## The schedule

`GET /api/v1/calendar` lists what airs and what comes out in a window of at most 62 days
(`from` and `to`, RFC 3339 instants): the episodes of every series, and the films in cinemas,
digitally or on disc. `entries` holds both, earliest first, each tagged with its `kind`:

- an `episode`, at the moment it airs in UTC, or at midnight UTC on its date where no provider
  knew the time;
- a `release`, at midnight UTC on its day, with `workId`, `date` and `releaseTypes` (`cinema`,
  `digital`, `physical`, cinemas first). The kinds that fall on one day are one release.

`works` carries every work the entries belong to, and `truncated` says that the window held more
than one answer carries and the latest are missing: ask for a shorter one. The episodes alone,
which 0.8 also listed apart as `episodes`, are the entries whose `kind` is `episode`.

A film comes out on the day it comes out **in the reader's country**, where that is known, and on
its own dates otherwise; a date fixed by hand stays where it was put. This holds in `/calendar`
on the site, the week and the month, in `calendar.ics` and in the airing feed. `region` asks for
another country (`region=FR`; anything but two letters is a `400`).

`calendar.ics` carries each release as an all-day event, named in the language asked — *Interstellar
— sortie en salles* — and the airing feed (`airing.atom`) has an entry for it. A film's own calendar,
`/api/v1/items/{id}/calendar.ics`, lists every release, a day each, under the UIDs
`release-{id}-{cinema|digital|physical}`: an app subscribed to it replaces its one event once. The
feeds are described with the others in [Calendars and feeds](exports.md#calendars-and-feeds). The site lists the
films beside the episodes on each day one comes out — in cinemas, digitally, on disc — in the week
with its poster and a chip a kind, in the month's cells after the day's episodes, and on the front
page's strip, counted apart: *15 episodes · 2 releases*.

## The tagline, the countries and the companies

TMDB's **tagline** is kept in every language TMDB gives it in — the catalogue's own, and each of the
work's translations — and shown under the title in the language a page or a client asks for, as the
title and the overview are; a tagline locked for one language stands over TMDB's in that language.
Every **country** a work was made in and every **company** that made it are kept, where only the first
of each was; the studio is the first company, or the one an anime source names instead. They are on the
work's page, and in its NFO as `<tagline>`, a `<country>` each, by its English name, and a `<studio>`
each after the studio itself. The tagline, the production countries, the production companies and the
AniList format can each be locked in the editor.

The **networks and companies** are kept besides as things of their own, once for every work they are
credited on: by TMDB's id — TMDB numbers its networks and its companies apart, so its network 174 is
AMC and its company 174 Warner Bros. Pictures — and by TheTVDB's, with the logo TMDB gives and the
country each is from. A work names each with what it did there: aired it, made it, animated it (one
of TheTVDB's studios), sold it. A role's list comes from the first source in the priority that lists
any — TMDB's networks, TheTVDB's studios — and the other completes the same companies with its ids:
TMDB's AMC and TheTVDB's are one network, found again by its name when only one of the two has named
it. TMDB's **keywords** are kept the same way, each by its id. The texts above, and their locks, stay
what they were: these double them, for pages and filters that go by an id. The logos are kept by the
media store as a work's pictures are, and served from it — a logo TMDB gives as an SVG aside, which
stays at TMDB's address (see [Keeping the media](media.md)).

## Collections

A film that belongs to one of TMDB's **collections** names it by TMDB's id, and the collection is kept
once for all its films, a record of its own: its name and overview in the catalogue's language and in
every other TMDB has them in, its poster and background, which the media store keeps as it keeps a
work's, and its films, held here or not, each as TMDB lists it — its title, its day, its overview, its
poster. TMDB's answer is kept with it, and the TMDB relay writes a collection over it (see [TMDB's
clients](relays.md#tmdbs-clients)). A collection is asked of TMDB when one of its films is refreshed
or synced and none is kept, or the one kept is a week old — never more often, nor for a refresh only
previewed — and by whichever reader wants it first where none is kept yet; it is kept from then on.
One TMDB says it has no record of is not asked about again for a day. Radarr (`/v1/movie/collection/{id}`) and the collection's page on the site read the one kept, in the
reader's language where TMDB has the collection in it, and a film's `.nfo` document its `<set>`, in the
catalogue's; where none is kept and TMDB cannot be asked, there is none to read. The films of a
collection that are not held here keep TMDB's addresses for their posters.

## Videos and pictures

Every **video** TMDB lists for a work is kept — where it is and its key there, what it is (a trailer,
a teaser, a clip, a featurette), its language and country, whether the work's makers put it out —
nine to forty-five of them for a film. The trailer a work is sent to Sonarr, Radarr and Plex with
stays the one chosen of them, the best official YouTube trailer, which can be locked.

TMDB's **pictures** keep the language written on them — none for a picture without text — and what
TMDB says of each: its size and how its members voted on it. Asked in the catalogue's language, in
English and without a language, a work keeps of each kind the best of each language worth having
first — the catalogue's, English, none, the work's own — then the rest as TMDB ranks them; a
background without text before one with. How many is the setting `tmdb.imageLimit`; the poster and
the background TMDB chooses lead as before, and a client that keeps one picture a kind is still given
the first.

| Setting | Default | Range | What it does |
|---|---|---|---|
| `tmdb.imageLimit` | `5` | 1 to 50 | How many of TMDB's posters and backgrounds a work keeps; key art and logos three fifths of it, rounded up — five, five, three and three by default, as before |

## The people

A work keeps TMDB's **writers** — the screenplay, the story, the novel — a series' **creators** and a
film's **producers** beside its directors, each with the job TMDB gives them: up to three directors, and
up to six of each of the others. Behind them comes the rest of TMDB's **crew**, the most telling jobs
first — the music, the photography, the editing, then every other job in TMDB's order — each credit with
TMDB's department and job (`Sound`, `Original Music Composer`); the job stays in the credit's character,
where its readers have always found it. Radarr is sent the departments and the jobs, and the page names
each job once with its people. The rest of the crew comes without a portrait: the media store keeps
every credit's, and the defaults keep no more of them than before. How many of TMDB's **actors** and
of its **crew** a work keeps are settings, on the Settings page:

| Setting | Default | Range | What it does |
|---|---|---|---|
| `tmdb.castLimit` | `25` | 1 to 200 | How many of TMDB's actors a work keeps, top of the bill first. Each is a row, and a portrait to fetch and keep. A work already held takes the new figure at its next refresh |
| `tmdb.crewLimit` | `30` | 0 to 500 | How many of TMDB's crew a work keeps, every department together, the directors, writers and producers first; none at 0 |

A person's **biography** is kept in every language TMDB has it in, read with their record the first
time their page is opened; the page in another language gives the one in that language.

A film made from Radarr's service alone no longer lists its composer and its editor among the actors: its
directors, writers and producers are kept, and the rest left out.

### TheTVDB's characters

TheTVDB lists a series' **characters** — the part, the person who plays it, TheTVDB's id of that person and
their portrait. The first of them, in TheTVDB's order, are read into the cast, and how many is the setting
`tvdb.castLimit`:

| Setting | Default | Range | What it does |
|---|---|---|---|
| `tvdb.castLimit` | `25` when unset | 1 to 200 | How many of TheTVDB's characters a series keeps, in TheTVDB's order. A work already held takes the new figure at its next refresh |

Each is matched to the person of the cast another source gave — by TMDB's id where both give one, else by the
name, whatever its accents, its case and the order of its words (TheTVDB writes some Japanese names family name
first), or by the name in its own script TMDB gives — and gives that person TheTVDB's id, and a part or a
portrait where the cast had none. One nobody else listed is added after the cast. Somebody who plays two parts is
one credit, the parts put together. A guest of one episode is not in the series' cast.

### Characters

A work keeps its **characters** besides, each a record of its own: the parts TheTVDB lists for a series or a
film — the cast's, up to `tvdb.castLimit`, never an episode's guests — and, for an anime, the twenty-five
characters AniList lists for the work's entry, the leads first, asked with the entry. TMDB names a part only in
its credit's text, which stays as it was: it is what ties a character to the actor who plays it, and no source of
characters itself.

Each character is kept once, whichever source lists it. Two are one when an id of one source says so, and never
when their ids of one source differ; else when their names are the same — the words of the name in any order,
whatever their accents and case, or the name in its own script — else when one person plays both and nobody else
in either list. AniList, then MyAnimeList, have the last word on its name, its picture and what it is to the work:
a lead, a supporting part or a background one; TheTVDB says only whether a part is featured, which makes it a
lead, and a character AniList does not list keeps TheTVDB's name. A character with an id is one record whatever
works list it, which its page gathers; one no source gives an id is the work's alone, found again by its name
there: two works' *Narrator* are not one. Two records found to be one character — one given an id the other holds
— are made one, their works, ids and voices together, unless they hold two ids of one source.

A character is played by a person of the work's cast: the one actor credited with that part by name — each part
of TheTVDB's *A / B*, TMDB's *(voice)* set aside — else the one actor credited who voices it in the work's own
language. It is filed under the person rather than the credit, so it follows them when two records of a person
are merged or a credit is split off; one whose credit a lock hides is shown on the site with nobody playing it,
and left out of TheTVDB's documents. For an anime, who voices it in each dub AniList knows of is kept with it, a
language at a time by its ISO 639-3 code (`jpn`, `eng`, `fra`) — some forty languages, another left out: each
voice's name, its name in its own script, its portrait and AniList's id. A voice is not a person of the catalogue's, and the index of people does not list it.
The characters' pictures and the voices' portraits are kept by the media store with the cast's photographs (see
[Keeping the media](media.md)).

A work takes its characters at its next refresh. The task `refresh.replay` fills TheTVDB's in from the answers
kept, without asking anybody; an anime's AniList characters wait for its next refresh, AniList not having been
asked for them before. A refresh a source does not answer keeps what that source gave each character — its name,
its picture, its role, its voices — whichever source's list holds it, and so does one that asks AniList without
the characters it refused once. The characters no work lists any more are forgotten within the hour, their
pictures with them, but for those a merge that can still be undone names. Each character has a page of its own, `/characters/{id}` (see
[A character](interface.md#a-character), and `GET /api/v1/characters/{id}` in
[The API](api.md#genres-networks-years-and-notes)), and the TheTVDB and AniList relays answer with them where
they answer from the catalogue (see [The relays](relays.md#answering-from-the-catalogue)).

### A guest is credited on the episode

TMDB's season documents, which a series is read with already, name each episode's **guests**, its **director**
and its **writers**. They are kept on that episode, not on the work: the work's cast and crew — what Sonarr,
Radarr, Plex and the NFO are given of it — are what they were. Plex's episode lists its own guests, director and
writers, and so do TMDB's and TheTVDB's records of it from the relays. An episode is the work's own, as TheTVDB may number
it: TMDB's id of the episode places the credit on the episode the merge gave that id, and a credit of an episode
the work does not list is left out. Each episode keeps as many guests as `tmdb.castLimit` keeps of the cast, in
TMDB's order; never a producer, whom a series credits on every episode. A refresh that brings no episode credits
— TMDB not asked, or not answering — keeps those held. A person's page lists them under the series, with how
many episodes and which years.

The same documents give the episode's **production code**, the studio's own number for it — `1ACX01`: it is on
the episode's page, in the native API as `productionCode`, and in both relays' records of the episode. An episode
held before it was kept gains it at the work's next refresh.

### Each person a record

Everybody the credits name is a **person**, a record of their own: one, whatever the credits call them, with the
ids TMDB, TheTVDB and IMDb file them under, the other names they go by, their name in their own script, and —
once their page has been read — what TMDB says of them: born when and where, a biography, portraits, what they
are known for. That is asked of TMDB the first time the page is read and kept a month, never for everybody a
refresh credits; a biography in another language than the catalogue's is asked when a reader asks for it, and
kept a day.

A credit is filed under its person as it is written, by these rules, in this order:

1. **Kept.** A credit the sources give again — the same kind, on the same episode or on none, naming the same
   TMDB id or else the same name — keeps the person it had. Whatever was decided by hand outlives the next
   refresh.
2. **TMDB's id.** The person with that TMDB id, or the one a person with it was merged into; else the person
   TheTVDB's id names, who is given the TMDB id; else a new record.
3. **TheTVDB's id**, for a credit TMDB gives no id for.
4. **The name**, the person's own or one they go by: the one person known by a TMDB id who goes by it; else the
   first person known by that name alone; else a new record.

What a source says beyond the name — TheTVDB's id, the name in its own script, a portrait — completes a record
found by an id, never one found by a name, which is a guess. A credit added by hand is filed the same way within
seconds of being added.

**At the upgrade** (migration 0041), a record is made of everybody the credits held name: one for each TMDB id,
under the name most of its credits give it, its other spellings kept among its names; one for each name the
other credits give. A credit giving a name and no TMDB id where exactly one person known by a TMDB id is
credited under that name somewhere is taken for that person — the actor typed in by hand, the guest TheTVDB
lists, are far more often the actor TMDB credits elsewhere than somebody else. Two people known by TMDB ids
under one name: the credit by name alone is neither. The risk is a **homonym** — somebody else of the same
name, filed under the better-known one — and the way out is to split the credit off on the People page.

On **People** in the administration, whoever maintains the catalogue lists everybody with what they did and how
many works credit them, or those known by no TMDB id, or those who share a name with somebody else — the likely
homonyms and duplicates — and puts a record right: **merges** two records of one person (the credits filed under
the one kept, which goes by the other's names and takes the ids it lacks; the other kept as a pointer, so that its
ids and its address lead there), **splits** credits off onto a record of their own, gives a credit typed by name
**the person it is of**, and **enters** somebody by hand with their ids. A record put right by hand keeps what
was typed: TMDB fills only what is left empty. A credit a lock hides names nobody: a person whose every credit is
hidden is neither in the index nor found by the search. Each of these writes is on the audit trail, under the
record it was made to: `person.created`, `person.updated`, `person.merged`, `person.split` and
`person.credited`.

**Somebody credited nowhere any more** — their work deleted, their credit gone from TMDB's answer — is
forgotten within the day that follows, as a character nobody plays is: the record goes, and its id is found
no more. Not a record made or put right by hand, nor one merged into another or that another was merged into,
nor one a change that can still be undone would bring a credit back to.

## A season's title in other languages

A season's **title and synopsis** are kept in every language TMDB has them in, read with the season's
document a refresh asks for anyway. A text locked on the season in a language comes before them.

Works already held gain what this section and the ones above describe at their next refresh.

## Genres

A genre is a record of its own, under a slug that is the same in every language — `drama`,
`science-fiction` — with its name in each language it is known in. The sources name a genre in the
language they are asked in, and some in their own words whatever they are asked: TMDB says "Drama"
in English and "Drame" in French, AniList "Sci-Fi" where TMDB says "Science Fiction", TheTVDB
"Children" where TMDB says "Kids". Each of these leads to one genre: the server knows TMDB's,
TheTVDB's, AniList's, MyAnimeList's and Fankai's genres by every name they go by in English and in
French, and TMDB's by the names it gives them in thirty other languages — "Komödie" and "コメディ"
are `comedy` — so a genre's page is named in the server's language too. A genre it does not know is
its name made into a slug — `Sword & Sorcery` is `sword-sorcery` — named as a source gave it. A
catalogue fetched in English and then in French, after the server's language changed, lists one
genre where it listed two, and counts each work once under it.

A work keeps its genres as its sources gave them — what Sonarr, Radarr, Plex and the NFO files are
given — and is listed under their slugs, a lock on its genres applied, as its other values are; TMDB's
combined series genres are their parts, "Action & Adventure" being Action and Adventure. Every work is
listed again in the background the first time the server starts with this, and a genre is filed as
soon as a work is listed under it. Each genre has a page of its own (see
[The site](interface.md#a-genre-a-network-a-year)).

## Wikidata, AniList's format and tags

TMDB's **Wikidata item** is kept as an identifier — `Q1079`, whether it arrives so or as a Wikidata address —
linked from the page and editable among the others.

The **format** AniList gives an entry — `TV`, `TV_SHORT`, `MOVIE`, `SPECIAL`, `OVA`, `ONA` or `MUSIC` — is kept
and shown on the page as a chip where it says more than *series* or *film*: an OVA is filed as one or the
other, and the chip says what it is. AniList's **tags** stay beside TMDB's keywords: keywords are gathered
from every source, each once whatever its case, where the first source with any gave the whole list.

## IMDb's titles by region, and its episodes

With IMDb's titles read (`imdb.akas`, a weekly list — see [IMDb's titles by region, and its
episodes](sources.md#imdbs-titles-by-region-and-its-episodes)), each work held keeps the titles IMDb gives
it: one row a title, with its **region** as IMDb writes it — ISO 3166-1 (`FR`), or a code of IMDb's own
(`XWW`, the world in English), none for the original title — its language where IMDb names one, and which of
`imdbDisplay`, `original` and `alternative` it is. They are not the work's alternative titles, and nothing
shows them but what Radarr is sent:

- **Radarr** is sent, after a film's own `AlternativeTitles`, the titles IMDb gives it in the regions of the
  setting `imdb.regions` as it stands for that Radarr — on the server, on its key or on the rule of its
  address — or, unset, in the country of the language it is answered in. Each is sent once, a title Radarr
  is sent already (its title, its original title, a translation's or an alternative title) left out whatever
  its case, spacing and punctuation; fifty at most a film. `Type` is `Tmdb`, as from `api.radarr.video`: Radarr
  files every alternative title under TMDB whatever it is told, and reads no language for one.

| Setting | Default | What it does |
|---|---|---|
| `imdb.akas` | `false` | Read IMDb's titles weekly |
| `imdb.regions` | unset: the country of the Radarr's language | The regions whose titles Radarr is given, `FR, BE, CA`; per key and per address too |

With IMDb's episodes read (`imdb.episodes`, weekly too), each series held keeps the episodes IMDb numbers —
the episode's IMDb id, the series', the season and the number. An episode of the catalogue is the one of IMDb's
with the same season and number in the official order — never a special — save where the numbers are known to
part: numbers IMDb gives two of its own episodes match neither, and a season IMDb numbers fewer episodes of than
are held here, other than the series' last, matches nothing. Such a match is the less sure for resting on
numbers, and is said to be:

- **An episode's `.nfo` document** carries `<uniqueid type="imdb">tt0959621</uniqueid>` after TheTVDB's and
  TMDB's — the default only when it has neither — in the export of the whole library and in
  `GET /api/v1/items/{id}/nfo/{season}/{episode}`.
- **An episode's page** shows IMDb's rating of it beside its own, named *IMDb* and marked *by number*, with a
  link to its page at IMDb and, in its record, what the match rests on.
- **The native API** gives them by work, a season at a time or all at once:
  `GET /api/v1/items/{id}/imdb/episodes?season=1`, answered whoever may see the work.

| Field | Meaning |
|---|---|
| `on` | whether IMDb's episodes are read (`imdb.episodes`); while they are not, `episodes` is empty |
| `episodes[].episodeId` | the episode's id in the catalogue |
| `episodes[].seasonNumber`, `episodeNumber` | its numbers, the official order's |
| `episodes[].imdbId` | IMDb's id of the episode, `tt0959621` |
| `episodes[].rating`, `votes` | IMDb's rating of it out of ten, and its votes — while IMDb's ratings are on (`imdb.enabled`) and it has one |
| `episodes[].matchedBy` | `numbers`: matched by its season and number |

The ratings come from IMDb's daily ratings list, which keeps the rating of every episode IMDb lists of a series
held while the episodes are read, beside the works' — and is read again within the hour after the episodes are.
Sonarr is given none of it: IMDb's episodes stay on the page, in the `.nfo` documents and in this API.
