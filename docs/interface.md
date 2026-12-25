# The site and the administration

The interface has two sides: a catalogue anyone allowed to may browse, and an
administration for the people who maintain it. This page covers how they are laid out
and how to move about them: the bar along the foot of a phone, the catalogue as a
list, the pages of a genre, a network and a year, of a company and a keyword, and of a character,
two works side by side, the administration's tables, its palette and its keys, the Settings page,
and the Jobs page.
What the administration's catalogue and
dashboard do is in [Editing](editing.md).

## On a phone

The site's places are along the foot of the screen, where a thumb rests: **Home**,
**Browse**, **Schedule**, **Seasons**, and a fifth, **More**. The place you are in is
marked by a rule as well as a colour, and exposed to a screen reader as the current
page; *More* is marked when you are in one of the places it holds. **More** opens a sheet
with what the four leave out: the collections, the selections (only while there is one to
show), the catalogue in numbers, the light or dark theme, the language, and the account —
or the way in for somebody who has not signed in, and the way out for somebody who has.

From a tablet's width up the same places are the tabs of the bar at the top, with the
catalogue's shortcuts hanging from the Browse tab, and the theme and the language beside
the search. The bar along the foot leaves its own height free at the end of every page,
the footer included, and honours the device's safe area where the browser reports one.

The administration has had such a bar of its own already.

A work's page puts its own there: *Watch*, *Trailer* and *Share*, and *More* for what is
wanted now and then — its official site, its dates in a calendar, another work beside it —
which a wide screen lists beside the title.

Two smaller things belong to a phone too. The rows that scroll sideways — a work's
seasons, a person's portraits and, on a phone, the related, similar and front-page rows —
fade at the edge where they go on, with two arrows to walk them. And a running series says
on its plate what airs next — the episode, its day, how far off — and how far its season has
got.

## The front page

It opens on the work of the day, one of the most followed, and says that is what it is; its trailer
plays there, where it has one. Then a row at a time, each its own reason to stop:

- **Airing this week**: one frame a work, on the first day it is on. Several episodes of an evening
  are one frame (`S01E01–E02 · 2 episodes`), what follows later in the week is counted rather than
  repeated, and a series that begins or comes back says so on its picture. The schedule has every
  episode.
- What the reader opened lately, kept in this browser alone.
- The first two selections.
- **Where to start**: the genres the catalogue holds most of, each behind a picture of one of its works.
  The row is left out while fewer than four have one, as in a catalogue just begun.
- The season's new works, then the latest arrivals with a trailer.

A work shown higher on the page is left out of the last two, unless that would leave them next to
empty; selections and recent works are always whole.

## A work's page

Its sections come in the order they are looked for: the synopsis and what airs next, the seasons, the
record with where to watch it, then the cast and crew, the pictures, the videos, the collection, the
works related and alike, and its other titles last. On a narrow screen the record comes under the
seasons; on a wide one it stands beside everything. The page's index follows the same order.

## The catalogue as a list

**Browse** shows its results as a grid of posters, to know a work by its cover, or as a
list, to read and compare. The switch sits beside the order. A row is a small poster, the
title, the year and whether it is a series or a film, the score, the status, up to three
genres and two lines of synopsis. The title is the row's only link, and the whole row is its
target. *Load more* is the same button in both views.

The list is `?view=list` in the address, so a view can be sent as a link; `?view=grid` is the
grid. What the reader chose last is kept in the browser, in `localStorage` under
`ams.browse.view`, and used for an address that says neither. An address that says one wins.
Clearing the filters never changes the view, and storage that cannot be read means the grid.
The browser skips a row until it is near the screen (`content-visibility: auto`), so a list of
a thousand works scrolls as lightly as a page of thirty.

## A genre, a network, a year

A genre, a network or a studio, a year and a decade each have a page: `/genre/drama`,
`/network/hbo`, `/year/1999`, `/decade/1990`. The genres, the network and the year a work's page
shows lead there. A page opens on its name — a genre's over a band in the colour its chips wear —
and how many works it holds that you may see; then the programmer's note on it, where somebody
wrote one (see [Editing](editing.md#the-programmers-note)); the five works rated highest; and then
every one of them in the catalogue's own list, with **Browse**'s filters, orders and views and the
page's subject always applied, never offered as a choice. A year's and a decade's page lead to the
ones on either side, and a year's to its decade.

A genre is the same genre whatever language its works were fetched in (see
[Genres](data.md#genres)): its page answers to any name it goes by — `/genre/drame` becomes
`/genre/drama` — and is named in the reader's language where the server knows it. A network's page
is the slug of its name, `canal` for *Canal+*; a decade's answers to any of its years, which
becomes its first. A link to one of these pages carries a preview of it — its name, its note or how
many works it holds, and the poster of the one rated highest — whenever a reader with no credential
may see the catalogue, as a work's and a selection's do.

## A company, a keyword

A work's page lists, beside its record, the networks and the companies credited on it, a role at a
time — the network, production, the studio, distribution — each with its logo and where it is from,
and each the way to its own page: `/company/{id}`, by this server's id for it, a network's and a
company's alike. The network and the studio the record names lead there too, where a company of
that name is credited in that role; the list of production companies under the record gives way to
the logos. A logo stands on a plaque of paper whatever the theme, as TMDB draws its logos for a
white page. TMDB's keywords, among the work's keywords, lead to theirs, `/keyword/{id}`; AniList's
tags still narrow the catalogue by their word.

Such a page opens as a genre's does — what it is, its name, its logo, how many works it holds that
you may see — then what it did for them and for how many (*Production · 3*), where it is from, the
way to it on TMDB, the five works rated highest and every one of them in the catalogue's own list.
It carries no programmer's note. The list is `/browse?company={id}`, or `?keywordId={id}`, which a
link may give on its own: a chip names the company or the keyword, and takes it off. The network's
page by the slug of its name, `/network/hbo`, is still there, and goes by the works' texts. A link to
a company's or a keyword's page carries a preview of it, as a genre's does — its name, how many works
it holds and the poster of the one rated highest — while it holds one a visitor may see. So does a
link to a collection's page, `/collections/{id}`, for a collection kept one of whose films a visitor
may see: its name and synopsis in the catalogue's language, and its poster; TMDB is never asked for
a collection to draw a preview.

A work's page keeps the crew under its cast, folded — everybody TMDB credits behind the camera, a
department at a time, the most telling jobs first — and open where there is no cast to put it under.
After the pictures comes every video the sources list, the trailer chosen for the work first. Nothing is fetched from YouTube or Vimeo for the list, not even a still: a YouTube video
plays in the trailer's own player once asked for, the others open on their own site. A season's
title and synopsis, and a person's biography, are in the reader's language where TMDB gave them in
it.

## A character

A work's page has one list for those who play in it and those they play, *Cast and crew*. Where the
work is dubbed — an anime — it goes by its characters, as TheTVDB and AniList list them (see
[Characters](data.md#characters)): the leads first, six of them and the rest folded, whoever plays
nobody listed there after them. Anywhere else it goes by the performers, each with the parts they play,
a part leading to its character's page. A character has its picture, its name — the way to its own page — what it is to the
work, its name in its own script, marked as in the work's language for a screen reader, and who plays
it, the way to their page, or *Performer unknown*; then who voices it in the dub chosen. Where the
characters are voiced in more than one language, a list above them chooses the dub: the reader's
language where there is one in it, else the work's own. A voice who is the performer already is not
named twice.

A character's page, `/characters/{id}`, is drawn as a filmography: its picture, its name and the one
in its own script, the way to it on AniList and on MyAnimeList, then a line for each work of the
catalogue it is in, the newest first — the year, the poster, the title, what it is there, a series or a
film — with who plays it and who voices it in each language. A work the reader may not see is left out,
and a character in none is not found. The page is open to visitors where the catalogue is, as a
company's is. A link to it carries a preview — its name, the works it is in (*A character in “Frieren”
and 2 more works*), in the catalogue's language, and its picture, else the poster of the newest of
them.

## Two works side by side

`/compare?a=…&b=…` puts two works side by side: their scores source by source, their years, how
long they run, how many seasons and episodes a series has, their networks or studios and their
genres, and the people both credit — those who made them first, then by their billing — with what
each did on each. Either work is chosen, or changed, by searching the catalogue in its column; the
address keeps both, so a comparison can be sent as a link.

## The administration's tables

Every register of the administration — the catalogue, the members, the keys, the audit
trail, the selections, the archives, what was sent to Sonarr and Radarr, the callers seen,
the invitations, a destination's deliveries, the runs of the tasks, the media by work and those
given up on — is one table, drawn the same way:

- **Its head stays at the top** while the rows scroll under it. Where the table is wider
  than its frame, the frame scrolls both ways and the head stays at its own top.
- **A column whose head is a button orders the rows**; pressed again, the other way. The
  head says which way to a screen reader (`aria-sort`). The catalogue's order is the
  server's, and lives in the address; the media by work are ordered by the server too, the
  most first; the other complete lists are ordered where they are drawn. A history read a
  page at a time — the audit trail, the deliveries, the sends, the runs of the tasks — keeps
  its own order: one page put in another order would say nothing of the others.
- **Columns and density**, the button beside each table: a box per column that can be
  hidden, two densities (*Comfortable*, *Compact*), and the way back to the table's own.
  What is chosen is kept with the account, so it follows its person from one browser to the
  next; without an account (a trusted address, authentication switched off) it is kept in
  the browser. A column added by a later version shows until somebody hides it.
- **Under 600 pixels of its own width**, a table is a column of cards: the row's name and
  its box at the head of each card, its actions at the end of that line, and each value
  after its column's name. It is the table's width that decides, not the screen's: a narrow
  panel beside a wide one gets cards too. A column a phone can do without (the catalogue's
  identifiers, a key's prefix) stays off the cards.
- **The rows are walked one at a time with the keyboard**: Tab lands on one row, the arrow
  keys move to the next or the previous, Home and End to the first and the last; Enter opens
  the row where a row opens something (a work's editor, a member's page, what a run did), and
  the space bar ticks its box.

## The administration's palette and keys

⌘K, or Ctrl K, opens the palette everywhere in the administration. Besides the places and
the search, it offers what can be done where it was opened:

- in the **catalogue**, to the works selected, or else to the row the focus is on: open its
  editor or its public page, refresh it, lock its overview as it is, enable or disable it,
  add it to a selection; and, for the catalogue itself, search it, start a new entry, select
  every work shown, or open one of its views;
- in a **work's editor**: save the changes not saved yet, and save then open the next work
  of the catalogue's list; refresh from the sources (the review first), lock or unlock the
  overview, enable or disable the work, add it to a selection, show the preview, open the
  public page, or the previous and next works;
- everywhere, for an administrator, **Run a task…**, which lists the tasks — those that
  cannot run now greyed out, with the reason — and, once one has started, opens the Tasks
  page, where it is followed.

A command that asks for a choice — which selection, which task — opens a page of its own in
the palette; Backspace in the empty field comes back. Each command shows its keys, which
work without the palette, though not while something is being typed unless ⌘ or Ctrl is
held:

| Keys | Where | What |
|---|---|---|
| `g` then `d`, `c`, `p`, `i`, `l` | everywhere | the dashboard, the catalogue, the people, the import, the selections |
| `g` then `t`, `m`, `b`, `a`, `n`, `u`, `k`, `s` | everywhere, an administrator | the tasks, the media, the backups, the audit trail, the notifications, the members, the keys, the settings |
| `/` | the catalogue | the search |
| `n` | the catalogue | a new entry |
| `r` | the catalogue | refresh the selection, or the row the focus is on |
| `r` | an editor | refresh from the sources, after the review |
| `p` | an editor | the preview |
| `j`, `k` | an editor | the next and the previous work of the catalogue's list |
| ⌘S or Ctrl S | an editor | save the changes, and stay |
| ⇧⌘↵ or Ctrl ⇧ ↵ | an editor | save the changes, and open the next work |

## The server log

*Administration › Server log* (`/admin/logs`, for administrators) shows the last two thousand
lines the server wrote, every secret in them masked: by level and by words, followed as they come,
the lines of one request a press away, downloaded as text or as JSON lines. The sidebar and the
palette lead there. [Monitoring](monitoring/README.md) says how the same lines reach
Loki, and the traces Tempo.

## The Settings page

*Administration › Access › Settings* (`/admin/settings`, for administrators) lists the server's
settings — every one is described in the [settings reference](settings.md) — apart from those
that have a page of their own: signing in and the APIs are on **Opening & APIs**, the order of
the sources on **Sources**, the media store on **Media**, the cache's spaces on **Cache**,
Sonarr's, Radarr's and Plex's connections on **Sonarr, Radarr & Plex**, and the destinations of
notifications on **Notifications**. The relays' own settings — whose key they ask with, what they answer
themselves from the catalogue (`tmdb.relayMode`, `tvdb.relayMode`, `anilist.relayMode`: *Ask the
service*, *The catalogue first*, which answers the works held here in the service's shape
without asking it, or *The catalogue alone*, which never asks the service),
whether they answer with the last answer kept when their service fails (`relays.staleIfError`),
where TMDB's clients fetch the pictures (`tmdb.images`) — are set on **Opening & APIs**, each with
what it changes said under it, and listed here as well. How much of TMDB's crew and of its pictures
a work keeps, `tmdb.crewLimit` and `tmdb.imageLimit`, stand beside the cast's, `tmdb.castLimit`.

- **Search.** A setting is found by its title, its key, a word of what explains it or the name
  of its group; every word typed has to be found. Accents and the ligatures œ and æ are folded:
  *oeuvres* finds *œuvres*. The index of the page follows what is left.
- **Modified.** A setting changed from what it began as is marked *Modified*, says what that
  was (*Default: …*), and goes back to it in one press, *Back to the default*. *Changed only*
  lists those alone. What a setting began as is the value the environment or the code gave it
  when the server started. `GET /api/v1/settings/server/-` carries it as `default`; it is absent
  for a secret and for a setting that begins unset, which counts as modified once it is set, and
  whose reversal is to set nothing.
- **How it was started.** What the server was started with — its version, its database, its
  public address, whether a TMDB key is configured, the policy at each door — is a section of its
  own at the foot of the page. It is read from the environment once, and cannot be changed from
  there: changing it means changing its variable and restarting.

## The Jobs page

*Administration › System › Jobs* (`/admin/jobs`, for administrators; some labels call it the
Tasks page) lists the **tasks** the server runs on its own and the history of their runs.

Each task shows when it runs, how it last went, and when it runs next. Any of them can be run
by hand — *Run now*, or *Run again* once it has run — and a run somebody started says whose it
was. *Log* opens what the run under way, or the last one, did: each work it took, and how that
went. A task that works through many works or files — refreshing everything, storing the media,
seeding from Sonarr and Radarr, a batch, the import rules, reading IMDb's titles or episodes or
TVmaze's index — can be cancelled, and stops after the work in hand.

| Task | Id | What it does |
|---|---|---|
| Refresh what is due | `refresh.sweep` | Works whose details have aged, asked of their sources again, a batch at a time |
| Refresh everything | `refresh.all` | Every work that has an identifier elsewhere, one after the other; can be stopped |
| Fill in from the answers kept | `refresh.replay` | What this version keeps of TMDB's and TheTVDB's answers and earlier ones let go — the networks and companies with their ids and logos, TMDB's keywords and videos, each picture's language, size and votes, each crew credit's department and job, TheTVDB's characters, and AniList's from an answer kept since — filled into every work from the answers kept with it, without asking either; by hand, once after an upgrade. TMDB's answers over six months old are passed over; the rest of the crew and the seasons' texts in other languages wait for each work's next refresh — the people to file and the season documents are not in the answers kept — or for *Refresh everything*, which brings them at once. Never beside a refresh in bulk |
| Anime identifier list | `import.anime` | The list that ties AniList and MyAnimeList to TheTVDB and TMDB, downloaded whole |
| IMDb ratings | `import.imdb` | IMDb's ratings file, downloaded whole and kept for the works held here |
| IMDb titles by region | `imdb.akas` | IMDb's titles file read through weekly once switched on, the titles of the works held kept; can be stopped. See [IMDb's titles and episodes](sources.md#imdbs-titles-by-region-and-its-episodes) |
| IMDb episodes | `imdb.episodes` | IMDb's episodes file read through weekly once switched on, the episodes of the series held kept; can be stopped |
| TVmaze's index | `import.tvmaze` | TVmaze's index of every series it lists, read weekly once switched on — page by page the first time, then the series changed since — and kept whole; can be stopped, and goes on from where it stopped. See [TVmaze's index](sources.md#tvmazes-index) |
| Wikidata's links between ids | `import.wikidata` | Wikidata's links between the sites' ids, read weekly once switched on by eighty-eight short queries, one after the other; the links read before stay until a reading completes. See [Wikidata's links](sources.md#wikidatas-links) |
| TheTVDB's deleted series | `tvdb.deleted` | TheTVDB's feed of the series it deleted or merged into another, read daily: a series held here among them keeps the numbering it was served by, frozen. Only while TheTVDB is configured and `numbering.fallbackAfter` is above 0, and said to have its source off otherwise. See [A series TheTVDB no longer knows](sonarr-radarr.md#a-series-thetvdb-no-longer-knows) |
| Import a batch | `import.batch` | The works of a batch started on the *Import* page, one after the other; see [Importing many works at once](editing.md#importing-many-works-at-once) |
| Import rules | `import.rules` | What the import rules bring in, each on its own schedule; see [Import rules](exports.md#filled-on-its-own-import-rules) |
| NFO export | `export.nfo` | A `.nfo` document for every work; see [Exports](exports.md#nfo-documents-and-their-artwork) |
| Store the media | `media.store` | Every picture and theme not kept yet, fetched and kept; can be stopped |
| Sweep the media | `media.sweep` | The media nobody points at any more, forgotten and deleted |
| Prepare the pictures | `media.variants` | The pictures kept before there were copies, prepared; by hand only, see [Media](media.md#preparing-what-was-kept-before) |
| Make the AVIF copies | `media.avif` | The posters' and backgrounds' AVIF copies, at night once switched on; see [Media](media.md#avif) |
| Renew the clients' certificate | `tls.renew` | The certificate of the clients' door, issued anew when fewer than thirty days remain |
| Check for a newer version | `update.check` | One anonymous request to GitHub, and only with `updates.check` on |
| Seed from Sonarr and Radarr | `arr.seed` | The catalogue filled from their libraries; see [Sonarr and Radarr](sonarr-radarr.md#filling-the-catalogue-from-their-library) |
| Back up the database | `backup.run` | An archive of the database, on the schedule *Backups* sets; run by hand, one kept until deleted |
| Rebuild the search index | `search.rebuild` | Every name a work, a person or an episode is found by, written again from the catalogue |
| Keep the catalogue's order current | `listing.relist` | The values works are sorted and filtered by, written again where they are behind — after an upgrade, after IMDb's daily list; every half minute, and a look that finds nothing behind leaves no run |

A task that cannot run says why: its source is switched off, a variable is not set, no media
store is configured, Sonarr and Radarr are not connected, or no import rule is switched on.
Through the API, `GET /api/v1/tasks` lists them and `POST /api/v1/tasks/{id}/run` starts one in
the background (`202`; `409` while it is running already). A batch is started from the *Import*
page alone, with its lines.

### Followed as they go

The page follows the tasks live: a run that starts, says how far it has got, or ends is on its
card within a second or two, with a bar that fills as it works — or that only says it is
working, for a run that does not know how many there are. It is the same whichever instance
makes the run ([Several instances](instances.md)): what the page is sent is read from the
history every instance writes and the holds they share, never from one process's memory. A line
under the title says how it is followed: *Followed as it goes*; *Asked for every few seconds*,
where the stream cannot be opened — a proxy that holds an answer back until it is whole, which
`X-Accel-Buffering: no` asks nginx not to; or *Paused while this tab is hidden*, when it is not
followed at all, and neither streamed nor asked for.

The stream is `GET /api/v1/admin/tasks/stream`: server-sent events named `tasks`, each the
whole board — every task as `GET /api/v1/tasks` gives it, and `newestRun` — sent at once and
then whenever it changes. It ends after five minutes and the browser opens another, which asks
for the credential again; a session that ended is followed no longer than that.

### When it runs

The tasks that run by themselves do so on a cadence of their own. *When
it runs* on their card keeps that cadence to **a window of the day** — `01:00` to `06:00`: a run
that comes due outside it waits for the window to open; an end before the start crosses
midnight — or replaces it with **the moments a cron expression names** — `0 4 * * 0`, Sundays at
four. An expression is five fields, minute, hour, day of the month, month and day of the week,
each `*`, a number, a range, a list or a step (`*/15`), with the English names of months and
days and `@hourly`, `@daily`, `@weekly`, `@monthly`, `@yearly` for theirs; when both day fields
are set, a day that matches either is one. The dialog says what a window is where you are, and
lists the next three runs in your own time as you write. A moment missed while the server was
down is made up once it is back, and after a failure the task's own wait before trying again
comes first.

Both go by the clock of the time zone the setting `schedule.timeZone` names — `Europe/Paris`, on
**Settings › Everything else** — and by UTC until it does; the import rules' expressions go by it
too. On the nights the clocks change nothing runs twice and nothing is lost: a time they skip —
half past two, in spring — runs as they change, one that comes twice in autumn runs the first
time, and an expression that leaves the hour open, `*/15 * * * *`, goes on through both hours.
Changing the zone moves every schedule at once.

A few keep a rule of their own beside it. The clients' certificate is renewed three days before
it ends whatever its schedule says. The check for a newer version is each instance's own, made
once more as it starts. The AVIF copies left to their own cadence are made at three, and a night
the server slept through is not made up for by day. The listing, at it every half minute, and
the import rules, each on its own schedule, take none.

Through the API: `PUT /api/v1/tasks/{id}/schedule` with `{"kind": "window", "from": "01:00",
"to": "06:00"}` or `{"kind": "cron", "cron": "0 4 * * 0"}`, `DELETE` on the same path to give the
task its own cadence back, and `POST /api/v1/tasks/schedules/preview` with the same body for the
next three moments — or a `400` that says why an expression names none.

**The history** is a page at a time — fifty runs and *Load more* — read under the day each ran
on (*Today*, *Yesterday*, then the date, in the browser's own time zone), with a day's failures
counted beside its name. Each run is a row of the
[administration's tables](#the-administrations-tables): its name, or Enter on the row, opens
what it did under it. It can be narrowed by task, by outcome and by who started the run.
*Failures only* at its head asks for the failed runs alone, and a history with nothing failed
says so. While the newest page is on screen it is read again whenever the stream says a run
started or ended — or, where it is asked for instead, every 20 seconds, every 3 while a task
runs; once older pages are loaded it stops, since a refresh would ask for every one of them. The
API is `GET /api/v1/jobs?limit=50&offset=N`, with `status` (`running`, `succeeded` or
`failed`), `kind` and `by` as filters; `total` says how many runs match.

## The dashboard

The administration opens on a dashboard that says what the server is, holds, keeps and did last,
and opens on **what there is to do**: works to put right, keys about to lapse, pictures given up
on. With a media store, a tile says how many media are kept, what they and their copies weigh,
how many were given up on — with, when any were, the way to the works they were for, the
catalogue narrowed to them (`?missing=mediaFailed`) — and which three works weigh most (see
[Media](media.md)). It is described with the catalogue's register that its lines lead into, in
[Editing](editing.md#what-there-is-to-do).
