# Changelog

Every release of arr-metadata-server, newest first. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and the versions
[Semantic Versioning](https://semver.org/): while the major is 0, a minor
may change what the API or the configuration means, and says so here.

## [Unreleased]

### Added

- **AniList's `previousAiringEpisode`**, the episode of an entry aired last,
  which its schema grew in December 2026: the AniList relay answers it from
  the catalogue, where a query asking for it was refused with `400` as a field
  AniList does not have (*local-first*, *local-only*), and writes into
  AniList's own the air dates corrected here, as it does for the next one.

## [0.19.0] — 2026-12-25

### Added

- **A way in by genre on the front page**: the four genres the catalogue holds
  most of, each behind a picture of one of its works, never one for adults.
- **The work of the day says so**, and its trailer plays from the front page.
- **The documentation has a front page of its own**: what the server is for,
  who asks it what, and one way in for Sonarr and Radarr, for Plex and for
  everything else. The README, which was that page, is now its *Overview*.

### Changed

- **A work's page comes in the order it is read**: the seasons are right under
  the synopsis, where they were below the cast, the characters and the crew;
  on a phone, the record and *Where to watch* follow them. The cast, the
  characters and the crew, three lists that named the same people, are one,
  *Cast and crew*: by character where the work is dubbed, by performer
  otherwise, the crew folded under it.
- **On a phone a work's title stands beside its poster**, not below it, and the
  synopsis comes into the first screen. What is wanted now and then — the
  official site, the calendar, the comparison — is under *More* in the bar at
  the foot.
- **The record no longer says twice what a panel beside it says**: the networks
  and studios listed among its companies, and the rating of the reader's own
  country among the releases.
- **The front page shows a work once.** The week has one frame a work, where a
  series with two episodes in an evening took two side by side; a frame counts
  the episodes that follow and says when a series begins or comes back, so the
  row *Back this week*, the same works again in posters, is gone. The season's
  row and the latest arrivals leave out what is above them.
- **A visitor downloads a fifth of the words**: the administration's, most of
  the interface's text, are a file of their own that only its screens fetch.
  The French dictionary goes from 248 to 52 kB. The build is refused when the
  first script, the styles or a dictionary passes its ceiling
  (`npm run sizes`).
- **The picture of the front page and of a work's page is seen again**: the
  ink over it kept to 84 to 86 % from edge to edge, where there was no text
  at all. It now keeps to the text, and lets the picture go past it: beside
  the text's column on a wide screen, above the text on a phone and a tablet.
  Every text over it stays at 4.5:1 or more, 3:1 for a title, even on a
  picture all white or all black. The front page's picture is a little taller,
  and a genre's tag has a ground of its own rather than whatever is behind it.
- **The footer is shorter**: its links are on one line, wrapped on a phone,
  where each had a line of its own.
- **A row's link to the rest reads *See all* on a phone**, where the full
  wording broke in two beside its heading.
- **The crew is read in French down to the sound department**: some eighty
  more jobs have their word — *Bruitage*, *Postsynchronisation*, *Montage des
  dialogues* — and those with the same one share a line, each person once.

### Fixed

- **Read in French, the site no longer answers for the United States.** On a
  server left in English, *Where to watch*, a film's release day and its
  rating were those of the United States for everybody, a country nobody had
  chosen. A page now goes by its reader's language where it names a country —
  France, or Canada for a browser set to `fr-CA` — on a work's page, in the
  schedule and in the catalogue's ratings. A country set in *Settings*, on a
  key or on an address still stands, and so does the one picked on the page.
  `GET /api/v1/auth/me` says which it is, as `regionChosen`.
- **A French page is no longer headed by an English logo.** A work's logo
  stands in for its title on the front page only where it says that title: in
  the reader's language, in the work's own while its title is the original
  one, or added by hand. *Le Voyage de Chihiro* was shown as *Spirited Away*,
  and its French title nowhere. On the light theme the title is always in
  words: logos are drawn white, for a dark ground.
- **One film is a *Film*, not *Films***: the front page, a work's page, its
  shared card, the search and the admin's lists named a single work by the
  menu's plural.
- **A season that only repeats its series' name is called by its number**:
  *Stranger Things › Stranger Things* is *Stranger Things › Season 1*, and
  *Stranger Things 2* is *Season 2*. The editor still shows what is stored.
- **An episode nobody has named yet reads *Episode 5***, in the reader's
  language, rather than TheTVDB's `TBA`. Sonarr is still sent `TBA`, as it
  expects.
- **An episode's production code is left out where it is `0`**, which is how
  TheTVDB says it has none.
- **The figures name a decade in French**: *Années 1950*, not *1950s*.

## [0.18.0] — 2026-12-23

### Added

- **Plex is told when a work changes here**: a third connection beside
  Sonarr's and Radarr's, the address of your Plex Media Server and its token
  (`arr.plexUrl`, `arr.plexToken`). With *Tell them of a change* on, a lock,
  an edit, a sync or a refresh that changed a work has Plex refresh that
  series or that film, in each of its libraries whose agent is this server's
  provider, ten seconds after the last change; a merge of two records, or its
  undo, at once. It no longer waits for Plex's own refresh, or for somebody to
  press *Refresh Metadata*. Plex is only read and asked to refresh an item:
  nothing is scanned, matched, edited or deleted there. The test button says
  which libraries take their metadata here; *Told lately* lists what was
  asked of Plex and how it went.
- **The theme music of the series, from Plex's theme library** (`plex.themes`,
  off by default): the half minute of MP3 Plex's own agent gives a series, for
  about six in ten. Plex's online service is asked, never a Plex Media Server,
  with a Plex account token given in `AMS_PLEX_TOKEN` (`PLEX_TOKEN`): sent to
  that one service, read from the environment alone, masked in the log. The
  address Plex answers with is signed and expires, so the sound is fetched
  once, from `tvthemes.plexapp.com` alone, and kept by the media store, which
  has to be on and keeping the themes; the series is then served the copy,
  Plex is given it, and the export writes it as `theme.mp3`. One lookup per
  series, remembered thirty days. A client that waits for a series it asked
  for is not kept more than five seconds on Plex: the series is served without
  its theme, and the next refresh asks again. A theme given by hand, by Fankai
  or by AnimeThemes comes first, and a film has none. Without a token or a store,
  nothing is asked and the Sources page shows the source off. `plex` is a
  provider like the others: in the order of the sources, in the provenance of
  `themeMusic`, in the credits and in the upstream metrics.
- **Three events a person waits for**, told when a refresh changes a work
  already held: `item.season_added`, a series gained a season — its name, its
  episodes known, the day it starts; `item.status_changed`, a series ended or a
  film came out, with the status before and after; `item.date_moved`, the day
  an episode or a film to come is due moved, or one was given its day — one
  message per work, the days already past left alone. A chat reads the fact
  itself, `Frieren: season 2 added`, where another event shows its name, and a
  Standard Webhooks or JSON receiver is given the work and what changed in
  fields. What a lock holds is never told of, nor an import, an edit by hand, a
  restore or a merge.
- **The relays can answer from the catalogue alone**: `local-only`, a third
  value of `tmdb.relayMode`, `tvdb.relayMode` and `anilist.relayMode`, on the
  Opening & APIs page. The service is never asked — for a server that runs
  offline, or the day a service closes. A work held here is answered as
  `local-first` answers it; any other is the service's own "not found"; a
  search, and TMDB's lists of what is trending, popular or discovered, hold the
  catalogue's works alone; a reference list is the one the relay last kept,
  else one written here, else an empty one; TheTVDB's sign-in is answered
  here; and what belongs to an account — a TMDB session, a TheTVDB user's
  pages, an AniList mutation or a query about somebody — is refused here.
  `/tmdb-images/` then serves what the media store keeps and nothing else.
  `relays.staleIfError` has nothing to stand in for, and the server's own
  refreshes go on as its sources' switches say.
  [docs/relays.md](docs/relays.md#running-offline) says what each answers.

### Changed

- The Sonarr & Radarr page is named **Sonarr, Radarr & Plex**, in the menu and
  at its head. Its address, `/admin/arr`, is the same.
- A work that Sonarr, Radarr or Plex could not be told of, because it did not
  answer, waits for that one alone: the others, which were told, are not told
  again at the next pass.
- A new notification destination is told of the three events above too, beside
  what enters and leaves the catalogue. The destinations that exist are left
  as they are: tick the events for them, unless they take every one (`*`).
- The reference lists a relay keeps — TMDB's configuration, countries and
  languages, TheTVDB's languages and statuses, the genres — are no longer
  removed after 180 days: a relay that answers from the catalogue alone has
  nothing else to give in their place.
- What a destination was told (`told`, in the log of its deliveries) carries a
  `data` object for the events that say more in fields.
- `sources.priority` begins as
  `tmdb,tvdb,skyhook,radarr,fanart,tvmaze,anilist,mal,fankai,fankaiwiki,animethemes,plex`.
  An order already set is left as it is: a provider it does not name comes
  last, which is where `plex` belongs.

### Fixed

- A theme in MP3 with no tag, whose frames carry a checksum or are MPEG 2.5's,
  is taken for the sound it is. It was refused as "not a sound this server
  keeps" — uploaded by hand, given by a provider, or kept from Plex's theme
  library, where a share of the themes are such files.

### Security

- An error Sonarr or Radarr answers with no longer repeats the API key it was
  sent, should it be in the answer.

## [0.17.0] — 2026-12-22

### Added

- **Plex is matched by the ids in the names of the folders and files**:
  `The Office {tvdb-78107}`, `{tmdb-…}`, `{imdb-tt…}`, in braces or square
  brackets. Plex reads them for its own agents alone and gives another provider
  the path; they were ignored, and such a series was matched by its title.
- **The theme music of anime**, from AnimeThemes (`animethemes.enabled`, off by
  default): the opening each series began with, found by the MyAnimeList or
  AniList entry of its first season, kept, played and given to Plex as a
  Fan-Kai's is.

### Fixed

- A season or an episode Plex asks for by the name of its series alone is no
  longer given to the first series the search finds. It goes to the one that
  goes by that very name, told by the year beside it when several do, and to
  none otherwise.
- An id Plex gives for a work not held yet is followed, for a Plex that may not
  see works for adults too: the work is fetched, and kept unless it is one. It
  was not looked at.

## [0.16.0] — 2026-12-22

### Added

- The search and the command palette find the characters of the works, by any
  of their names: a character opens its page, or the best-known work it is in.
  The native API's `/search` answers with `characters`, the MCP server's
  `search` tool too.
- **The schedules go by a time zone**: `schedule.timeZone`, `Europe/Paris`, on
  the Settings page. Every window and cron expression, the import rules' too,
  is read in it, through the changes of summer time; the interface shows the
  hour it comes to where the reader is. UTC unless it is set, as before.
- **Five more tasks take a schedule** on the Jobs page: the certificate's
  renewal, the sweep of the media, the AVIF copies, the check for a new
  version and TheTVDB's deleted ids. Left alone, each runs as it did.
- **Each run of a background task is a trace** where traces are sent: named
  after the task, with the run's id in the history, the calls it made to the
  providers under it, and why it failed. The lines of the log written
  meanwhile name the trace.
- **An episode's guests, director and writers go to Plex** with the episode,
  and to TheTVDB's clients in the episode's extended record from the relay, as
  they already went to TMDB's.
- **An agent may write through the MCP server**, when asked for twice: the
  setting `mcp.write`, off by default, and a key of the new `mcp:write` scope,
  which only an administrator issues. Eight more tools then bring a work in,
  refresh one, correct a field and lock it, lift that lock, switch a work on
  or off, change a hand-made list and run a task, through the native API's own
  checks, journal and audit trail. What a person locked or entered by hand is
  refused them, and none deletes anything.
- An episode keeps its production code, `1ACX01`, as TMDB gives it: on its
  page, in the native API, and in both relays' records of it. A work held
  already gains them at its next refresh.

### Changed

- Somebody credited on no work any more is forgotten within the day, as a
  character nobody plays was. A record made or put right by hand is kept, and
  one a merge or a change still to be undone speaks of.
- The real clients the server is checked against are now Sonarr 5.0.0.3190
  beside 4.0.20, and Radarr 7.1.1 beside 7.0.3; Yamtrack 0.26.3 too.

### Fixed

- On PostgreSQL, a search forgives two letters swapped in a short name —
  "freiren" for "Frieren" — as it does on SQLite.
- A genre TMDB names in a language other than English or French — "Komödie",
  "コメディ" — is the genre it is, where it was filed as one of its own beside
  it. The names of TMDB's genres in thirty languages come with the server, and
  a genre's page is named in the server's language. Every work is listed again
  in the background at the first start.
- Among several instances, a picture one of them keeps or makes AVIF copies of
  is known to the others at once with its size, its colour and its placeholder:
  they learnt those at the next reading of the index, up to ten minutes later.

### Security

- `object_store` 0.14.3, which speaks S3 without `humantime`: that crate is
  out of the tree, and RUSTSEC-2026-0542 no longer set aside.

## [0.15.4] — 2026-12-20

### Changed

- A backup given a passphrase is encrypted by `age` 0.13, into the same
  file as before: the reference `age` 1.3 opens an archive made here, and
  this server restores one encrypted there.
- The doors are served through `axum-server` 0.9, and the MCP endpoint by
  `rmcp` 3.13, whose Streamable HTTP transport keeps a session while a
  request of its is in flight and replays, on a stream taken up again, only
  what followed the event named. Some hundred and seventy other crates move
  to their releases of a week or more.
- The interface carries React Router 8.5.4, TanStack Query 5.108 and
  Tailwind CSS 4.3.5, and is checked by Vitest 5.1, `eslint` 10.17,
  `typescript-eslint` 8.75 and Playwright 1.66, which brings Chrome 160:
  the image CONTRIBUTING.md names for drawing the pictures follows it.
- The image's server is built by Rust 1.100, where it was 1.99, with
  cargo-auditable 0.7.8; CI's own services are PostgreSQL 18.7 and Valkey
  9.2.2.
- `compose.multi.yaml` keeps its media in Garage v2.6.0, which mends two
  flaws of its S3 API — a bucket's quota not checked when an object is
  copied, a panic on a posted object — and asks nothing of its
  configuration.
- The real clients the server is checked against are now Sonarr 4.0.20 and
  5.0.0.3041, Radarr 7.0.3 — a new major, which asks nothing new of the
  server — and Plex Media Server 1.43.6: the 149 checks of
  `scripts/e2e-stack.sh` pass against them as they stood.

### Fixed

- `scripts/e2e-multi.sh` waits for its PostgreSQL over TCP: the image's
  setting-up server answered on its socket, and an instance started on that
  answer found the port closed under it. `scripts/e2e-relays.sh` sends its
  path that climbs as written, which a recent curl resolved itself before
  asking.

### Security

- The interface is built by `vite` 8.4.2, past GHSA-p4f5-76q4-ffq7, which
  covers 8.3.0 to 8.3.6: a development server that could be reached from
  the network ran what it was sent. `npm run dev` listens on its own
  machine alone, and nothing of Vite reaches the image.
- `serde_json` 1.0.157, past RUSTSEC-2026-0649, -0650 and -0659, and `ecdsa`
  0.17.1, past RUSTSEC-2026-0675 — a P-521 signature's nonce used twice,
  where the server only checks an identity provider's signatures and signs
  nothing with it. The weekly reading of the advisories failed on these
  four.
- With `age` 0.13, `crypto-bigint` 0.5 and `curve25519-dalek` 4 are out of
  the tree, and RUSTSEC-2026-0387 and -0620 are no longer set aside.
  `serde` 1.0.229, `pin-project-lite` 0.2.17 and `ecdsa` 0.17.0, withdrawn
  by their authors since they were taken, are replaced.
- The documentation site's lockfile holds `css-what` 8.1.0, past
  GHSA-2xp8-p559-r942, GHSA-4x64-245j-54h4 and GHSA-9j36-46c5-8qff: `svgo`
  4.1.0, the latest, still asks for 7, so `site/package.json` overrides it
  there. It only runs while the site is built, with Starlight 0.43.2 and
  Astro 7.4.14 now.

## [0.15.3] — 2026-12-05

### Fixed

- Signing out from a work's page could leave that work on the shelf of the
  works opened lately, for whoever used the browser next. The end of a
  session reset what the site tells everybody alike too, which drew the
  whole site again from its loading screen; the work's page came back while
  the sign-in page was still loading, and noted itself on the shelf just
  cleared. That answer is kept now, and a page notes its work once per
  opening rather than each time it reads it again. The end-to-end test that
  caught it now and then holds the sign-in page back, so it meets the race
  every run.
- A debug build of the server could abort with a stack overflow about a
  minute after it started on a catalogue with works due for a refresh: the
  sweep's refresh of a series was built inline, and a copy of it sat in the
  frame of each wrapper polling it, until the worker's 2 MiB were full. A
  work's refresh, and each of the ways a series or a film is refreshed, is
  now boxed where it is made; the same sweep runs on half that stack. A
  release build was not affected: it ran the same sweep on a quarter of the
  stack before the change.

## [0.15.2] — 2026-12-05

### Changed

- The compose files give PostgreSQL 256 MB of shared memory (`shm_size`):
  Docker gives a container 64 MB of `/dev/shm`, and a large reading run by
  several workers at once failed past it with "could not resize shared memory
  segment … No space left on device". docs/install.md says what to give a
  PostgreSQL run otherwise.
- The AniList relay counts the follow requests AniList's schema grew by
  December 2026 (`FollowRequest`, `SentFollowRequest`, `Page.followRequests`,
  `Page.sentFollowRequests`) among what makes an answer somebody's, never
  kept: AniList shows them only to a query signed with its viewer's token,
  which the relay never kept either, and the list follows the schema.

### Fixed

- A season's poster chosen here reaches TheTVDB's record of the season
  through the relay when TheTVDB has none: TheTVDB leaves `image` out of
  such a season, as its swagger says since 4.9.0, and the poster was only
  written over one already there.

### Security

- `cookie` 0.18.3, `url` 2.5.9, `sqlx` 0.9.1 with `libsqlite3-sys` 0.40
  (SQLite 3.54), `openidconnect` 4.1 with `curve25519-dalek` 5.1, and `rmcp`
  3.12, past RUSTSEC-2026-0594, -0592, -0459, -0620 and -0462; the
  documentation site's `astro` 7.4.13, past GHSA-mh32-jxcr-mh9f and
  GHSA-r3h5-4585-7x3w. `curve25519-dalek` 4.1.3 stays through `age` 0.12,
  its advisory set aside with its reason — x25519 is not affected, and the
  backend at fault needs a nightly compiler — and so does `crypto-bigint`
  0.5's, until `age` 0.13 is taken.
- The interface's lint tools, `eslint` 10.16 and `typescript-eslint` 8.74,
  bring `minimatch`, taken to 11.0.10 past GHSA-g3hv-75wg-m249,
  GHSA-c859-jr93-m5j4 and GHSA-3924-r96c-gp9w,
  and `cross-spawn` is taken to 7.1.1 past GHSA-ghv9-86vm-4v8m,
  GHSA-m6qr-m48x-3xhh and GHSA-w3gc-668g-rf8f. Neither reaches the image:
  both only run while the interface is built and checked.
- `chrono` and `humantime`, declared unmaintained (RUSTSEC-2026-0543 and
  -0542) without a known flaw, are set aside with their reasons: `chrono`
  is in the public API of `object_store` and `oauth2`, which can leave it
  only in a major release, and `object_store` is replacing `humantime` in a
  0.14 release. The dependency scan reports a new advisory again instead of
  failing on these two every time.

## [0.15.1] — 2026-11-04

### Fixed

- Reading Wikidata's links failed — "line 153945 of Wikidata's answer for
  TheTVDB's films is no row of the table" — once a site's query came to the
  sixty seconds Wikidata's query service gives one: TMDB's films and TheTVDB's
  did by November 2026, and the service cut them partway. Each site is asked in
  eleven parts now, its ids by their last digit and what ends in none, each a
  few seconds.

## [0.15.0] — 2026-11-03

### Security

A review of the whole server, area by area, and of what semgrep, CodeQL,
gitleaks, trivy and zizmor find in it. Nothing let a caller past a guard; what
follows let one cost the server too much, see what was not theirs, or keep
what they had lost.

- **Signing in.** Failed sign-ins locked an account for everyone, so a guesser
  could shut the administrator out of their own server; they are counted per
  account and address now (an IPv6 /64 as one), each before its password is
  checked and with one atomic count on the cache server, and guessing from
  many addresses meets a bar five times higher that never applies to an
  address the account signed in from in the last thirty days. Concurrent
  guesses no longer slip past the count while it is read, and a full count
  forgets its oldest rather than stop counting. A run of failed sign-ins, or of
  returns from the identity provider, from one address is one audit row with
  its number; a return nobody started here is not written at all.
- **Accounts and keys.** A member could get round an administrator's pause of
  their key by deleting it and making another; the pause stands on the member
  now, until an administrator enables one of their keys or lifts it
  (`DELETE /api/v1/users/{id}/keys-pause`). Tying an identity-provider login to
  an account asks for the account's password — or has the provider sign the
  person in again, for an account with none — where a session alone did; the
  owner can untie it from their account page, an administrator's password
  reset unties it, and the journal says who tied and who untied.
- **The identity provider's client** refuses link-local and metadata addresses
  at connect time (loopback excepted), judges the provider's endpoints before
  it asks any of them, and sends no Referer.
- **A trusted proxy** that forwarded a request without an `X-Forwarded-For`
  hop made every client look like the proxy, whose address the allowlist
  admits; the client is unknown now, refused by every allowlist, and the log
  says so.
- **Load.** One address could hold every connection of a door — idle HTTP/2
  connections that answer pings, slow readers: no network holds more than 64
  now (a trusted proxy's and this machine's excepted), a connection with no
  request in flight for two minutes is closed, and a response its peer does
  not read is given up on after a minute. Searches, facets, lists and figures
  no cache held are read three at a time, a caller waiting more than three
  seconds answered `503` with `Retry-After`. Link previews, a network's page
  and `/ready` asked the database afresh for every request: previews count
  against the caller's allowance and are kept five seconds, the catalogue's
  mark and `/ready`'s answer are asked once in five seconds, and a network's
  slug is matched in memory. `/tmdb-images/` has a quota of its own, ten times
  the requests', and hands on 16 pictures at a time. Search terms are cut at
  200 characters at every door, as the catalogue's own search always did.
- **Pictures.** One picture could take some 700 MB to decode, as only the
  decoder's own buffer was bounded: decoding is counted by the byte a pixel
  from the picture's header before anything is decoded, a picture that would
  hold more than 256 MB is served whole, and the pictures decoding together
  share those 256 MB. A copy made on demand waits for its turn before reading
  the original, at most 32 are made at once, and each counts against the
  caller's rate limit. An upload is cut off as it is read, at the weight its
  first bytes say it may have, and a writer who is not an administrator keeps
  1 GiB of uploads all told. A writer is told only that a picture could not be
  fetched, no longer how or after how many tries — which let a typed-in
  address map the private network.
- **Relays.** TheTVDB's relay read every season, episode and character kept
  without a TheTVDB id on each request for a negative number: a number no id
  made here can be is answered at once, the others are found in maps read once
  while the catalogue stays as it was, and seasons and orders' episodes are
  indexed by TheTVDB's id (migration 0053). A reference list asked with a
  made-up parameter or header filed a new database row each time: lists are
  filed under their path and the language and region asked, 512 at most per
  relay. TheTVDB's and AniList's relays key their answers on the Accept,
  Accept-Language and Content-Type they ask with, as TMDB's does.
- **Outbound requests** send no Referer, which handed the next host of a
  redirect the address it came from, key included; TMDB, Fanart.tv, TheTVDB
  and MyAnimeList follow a redirect only within the origin first asked. A
  series' IMDb id went into TMDB's `/find` path unchecked; it is checked as a
  film's is and written as one segment.
- **Logs.** A sign-in's `code`, `state` and `session_state`, TMDB's
  `session_id`, `guest_session_id` and `request_token`, and an `auth`
  parameter are masked as the other keys are; an import rule that could not
  fetch its list wrote reqwest's error, address and key included, into its
  history and the log; a database address whose password holds an `@`, or
  that carries it as `?password=`, was written in part.
- **Backups.** Archives, and the copy of the database one is made from, were
  readable by every user of the machine: they are written for the server's
  user alone (0600, new directories 0700), `config check` warns when archives
  are not encrypted, and downloading one is written to the audit trail. A
  restore wrote the archive's column names into SQL as they stood, so a crafted
  archive could run statements of its own: names are quoted, and such an
  archive is refused.
- **Elsewhere.** The trailer's frame is sandboxed. `trust-ca.sh` checked a
  pinned fingerprint against a decoding of the whole file while installing
  every certificate in it: a fetched or pinned file must be exactly one
  certificate. History lines gitleaks takes for secrets are named, each with
  why it is none, in `.gitleaksignore`.

### Changed

- `transfer` refuses a database URL with a password among its arguments: such
  URLs are read from `AMS_TRANSFER_FROM` and `AMS_TRANSFER_TO`, which a
  process list and a shell's history do not keep.
- A provider's upstream that redirects `http://` to `https://` is no longer
  followed there: give it as `https://`.
- Tying an account to the identity provider is a button on the account page
  that asks for the password (`POST /api/v1/account/provider`); untying is
  beside it (`DELETE /api/v1/account/provider`).
- The interface's `react-router` is 8.5.1, a week old: it mends the
  `document.startViewTransition` type 8.5.0 declared, which had kept it at 8.4.

## [0.14.0] — 2026-11-03

### Added

- The AniList relay can answer the anime this server holds itself
  (`anilist.relayMode = local-first`, on *Opening & APIs*): a query about
  entries held here — `Media` by AniList's or MyAnimeList's id, a work or one
  of its seasons or cours as the anime identifier list places it, a `Page` of
  such entries named by their ids, filtered and sorted, their schedules,
  AniList's genres — is read as GraphQL reads it, variables, fragments,
  aliases and directives included, and answered in AniList's shape from the
  catalogue, its corrections, its characters and what AniList and MyAnimeList
  last said of the entry, without AniList. Works and relations for adults
  follow each key's adult policy; a query past what a client sends — longer,
  deeper or wider — goes to AniList whole. Searches, pages of AniList's
  catalogue and anything only AniList can say are still AniList's; a query
  about entries held here that asks for what AniList's schema does not have is
  refused here, in AniList's own words. `relay` stays the default; see
  docs/relays.md.
- A work entered by hand is known to AniList's clients by the number every
  other dialect hands it; with `wikidata.enabled`, a work the catalogue ties to
  no AniList id is known by the one Wikidata ties to it.
- Characters are things of their own (migration 0049): TheTVDB's parts and
  AniList's characters — one character once, whoever lists it — each with its
  ids, its picture, what it is to the work, the person of the cast who plays
  it and, for an anime, who voices it in every dub AniList knows of. A refresh
  a source does not answer keeps what that source gave each character; one
  character kept as two rows is made one, and those no work lists any more are
  forgotten within the hour, with their pictures. Works held gain TheTVDB's
  from the answers kept (`refresh.replay`), and AniList's at their next
  refresh.
- Collections are kept: their name and synopsis in every language TMDB has
  them in, their pictures, their films — asked again with one of their films,
  at a refresh or a sync, once a week at the most, and a day after TMDB said
  it has no such collection — and Radarr, the collection pages and the NFO
  export read the one kept. Companies' logos, collections' pictures,
  characters' pictures and their voices' portraits are kept by the media
  store, as a work's pictures and the cast's photographs are, and the works
  whose media failed include those whose characters' pictures or voices'
  portraits did. A company's logo or a collection's picture given up on is
  counted once, on the Media page, and is no failure of each work that shows
  it. A work's media list (`GET /api/v1/items/{id}/media`) names them all
  beside its own, as its totals count them, and a copy of one may be
  forgotten from the work.
- With `tmdb.relayMode = local-first`, a collection the catalogue keeps one of
  the films of is answered here in TMDB's shape — in the language asked, with
  its pictures and its translations — and with `tvdb.relayMode = local-first`,
  TheTVDB's `characters/{id}` and the people of a held work's records are the
  catalogue's characters, a character asked alone written as TheTVDB writes
  one: the series or the film it is of as its name, picture and year, its
  translations, aliases and tags as lists.
- TVmaze's index of every series it lists can be kept (`tvmaze.index`, under
  *Settings › Further sources*; migration 0050): read page by page the first
  time, some four hundred pages at TVmaze's pace, then weekly for the series
  TVmaze changed since, by the task *TVmaze's index* (`import.tvmaze`), which
  can be stopped and goes on from where it stopped. Of each series it keeps
  the name, kind, language, status, days, network or web channel, country,
  TheTVDB, IMDb and TVRage ids, and weight. A series search that finds nothing
  while a source that could have found it did not answer lists the series the
  index finds by that name, under their TheTVDB ids, where it was a `502`, and
  so do Sonarr's `tvdb:`, `imdb:` and `tmdb:` lookups by the ids it files.
  Nothing it lists is kept as a work. A series TVmaze lists that cannot be read
  is passed over rather than forgotten, and a reading that ends far below the
  highest id kept forgets none. TVmaze is credited on every page while the
  index is on.
- A work TMDB gives no popularity — one entered by hand, or every work of a
  catalogue TMDB does not serve — is given one worked out here, from TVmaze's
  weight of a series and how many votes IMDb's daily list sees it gather a
  day, placed on TMDB's scale among the works held: the catalogue's lists, the
  search and the similar works rank by it where TMDB's is missing, and it is
  never written in place of TMDB's, nor as AniList's. It is worked out again
  after each reading of IMDb's ratings or TVmaze's index, and daily; IMDb's
  votes of the works held are kept eight days for it.
- Wikidata's links between the sites' ids can be kept (`wikidata.enabled`,
  under *Settings › Further sources*; migration 0051): read weekly by eight
  queries to Wikidata's query service (`AMS_WIKIDATA_ENDPOINT`), one after the
  other, by the task *Wikidata's links between ids* (`import.wikidata`) — a
  million links, some thirty-six megabytes in SQLite and a hundred in
  PostgreSQL — the links read before kept until a reading completes. An id a
  client asks by then leads to the work held here under another of its ids —
  TMDB's `/3/find`, TheTVDB's `search/remoteid` with `local-first`, Sonarr's
  and Radarr's `imdb:` and `tmdb:` terms, AniList's entries — and, where TMDB
  does not answer, has no key or knows no work by an IMDb id, to the ids TMDB
  and TheTVDB are asked by. The links only find ids, and never change the one
  a client holds a work by: a series TMDB alone names keeps its number and its
  numbering, whatever TheTVDB id the links know for it.
- A series TheTVDB deletes, merges into another or no longer knows keeps the
  numbering Sonarr matched its files by, frozen as its aired numbering
  (`tvdb-last`, *TheTVDB (as last given)*; migration 0052); the episodes that
  air afterwards are added after it — from TMDB's own numbering, else from
  TVmaze, or, for a series merged into another, from TheTVDB under the id it
  kept, which the work takes while answering to its own. TheTVDB answering
  `404` at two refreshes in a row, twenty hours apart at the least, sets it
  off, and so does the daily task *TheTVDB's deleted series* (`tvdb.deleted`),
  which reads TheTVDB's feed of updates while TheTVDB is configured and
  `numbering.fallbackAfter` is above `0` — as TheTVDB writes it: the kind of
  record a series was merged into is `mergeToType` there, where its swagger
  says `mergeToEntityType`, and a series merged into a film is read as
  deleted. Sonarr v5 is sent `metadataSource` `tvdb` meanwhile; the audit
  trail and the notifications say it as they say TMDB's numbering in
  TheTVDB's place, and **Back to TheTVDB** gives the series back by hand.
- A work's page lists its characters — each with what it is to the work, who
  plays it and who voices it in the dub chosen — and each has a page of its
  own, `/characters/{id}` (`GET /api/v1/characters/{id}`, open to visitors
  where the catalogue is), with every work of the catalogue it is in. The task
  page, the Sources page and the settings know TVmaze's index, Wikidata's
  links and TheTVDB's deleted series; the numbering banner says why a series
  TheTVDB no longer knows is served as it was, and what giving it back did;
  the AniList relay's mode is set beside TMDB's and TheTVDB's. A link to a
  company's, a keyword's, a character's or a kept collection's page carries a
  preview.

### Changed

- What the TMDB relay writes itself — a work's documents with
  `tmdb.relayMode = local-first`, the catalogue's works in a search, the works
  changed here on `/3/movie/changes` and `/3/tv/changes` — lists a work for
  adults as the caller's key or address rule says (`adult.clientPolicy`), as
  the TheTVDB relay does, where it followed the server's setting alone. The
  AniList relay's own answers do the same.
- The records TheTVDB's relay lays on its `updates` feed for the works changed
  here carry the fields TheTVDB's own records of an update carry, as its feed
  writes them: no `mergeToId` nor `mergeToEntityType`, which its swagger
  describes and its feed leaves out of an update.
- A `/3/find` that TMDB answers with no work at all is answered with the work
  held here under the id asked — or, with `wikidata.enabled`, under another id
  of its Wikidata item — in `relay` too, as `local-first` answers it: TMDB does
  not know every id a work carries.
- AniList is asked, with an entry, for its characters and their voices, every
  studio with its id and whether it is a main one, its tags' ids and its count
  of members, where it was asked for the main studios' names alone: what the
  relay's own answers need. A query AniList refuses for the characters is sent
  again without them, and so is every later one.
- The catalogue's two indexes on TMDB's popularity, which no list read any
  more, are replaced by two on whichever popularity a work has, TMDB's or the
  one worked out here (migration 0050).
- No `item.renumbered` is told while an order is frozen as a series' aired
  numbering — by a person, or as TheTVDB last gave a series it no longer
  knows: that order is what the clients are sent, and the series' own episodes
  moving moves nothing they are sent.
- The archives and `transfer` carry TVmaze's index and Wikidata's links, as
  they carry IMDb's lists, so that a database restored or moved has them at
  once: from a PostgreSQL, a million rows more to copy, and some thirty-six
  megabytes of the archive's database.

### Fixed

- A series TheTVDB answers `404` for — a duplicate it deleted, most often —
  was renumbered by TMDB at its next refresh without a word: TMDB's episodes
  took the place of TheTVDB's, and Sonarr matched its files anew. A `404` of
  TheTVDB's for a series held here is read as TheTVDB not answering: what
  it gave stays, its numbering with it, the work keeps its TheTVDB id whatever
  TMDB says, and it is refreshed in part, tried again sooner.
- The French interface elides before a name that begins with a vowel:
  « Conditions d’AniList », « Affiche d’Inception », « dans le rôle
  d’Eleven » — no longer « de AniList ».
- The Access page's switches were named, for a screen reader, "Answer on
  the TMDB relay API" and « Répondre sur l’API API native »: they are "TMDB
  relay: answer calls" and « API native : répondre aux appels » now, and the
  relays' choices say « le relais TMDB » in French.

## [0.13.0] — 2026-11-02

### Added

- The relays stand in for a service that fails. When TMDB, TheTVDB or
  AniList cannot be reached or does not answer in time, answers `429` or a
  `500`, `502`, `503` or `504` — or, for AniList, `403`, its API switched
  off; for TheTVDB, will not sign this server in — the last good answer
  to the same request is served, with an `Age` header and the locks written
  in: up to a week old for TMDB and TheTVDB, a day for AniList. TMDB's and
  TheTVDB's reference lists — TMDB's configuration, genres and
  certifications, TheTVDB's languages, genres, types and statuses — are kept
  in the database too (migration 0047, `relay_document`), up to 180 days, and
  answer when the memory holds nothing, after a restart for instance. Nothing
  asked with a client's own key, nothing about somebody's account and no feed
  of changes ever stands in. `relays.staleIfError`, on by default and set on
  *Opening & APIs*, turns it off; `ams_relay_stale_total` counts what was
  served so.
- Requests a relay is asked the same at once share one exchange with the
  service.
- TMDB's pictures can come from this server: with `tmdb.images = server` on
  *Opening & APIs*, the media store on and `AMS_PUBLIC_URL` set,
  `/3/configuration` gives `{AMS_PUBLIC_URL}/tmdb-images/` as the address of
  TMDB's pictures, and Jellyfin, Kodi, Kometa and Emby fetch them there; the
  page says which is missing when `server` cannot take effect. The gate,
  `GET /tmdb-images/{size}/{file}`, serves a picture the store keeps from the
  store, and hands any other on from image.tmdb.org without keeping it; it
  takes TMDB's sizes and its site's crops alone, and names of TMDB's pictures
  alone. It is guarded as the TMDB relay is, `AMS_TMDB_AUTH=apikey` reading
  as `allowlist` there since a picture's address carries no key; an address
  it lets in is not held to `AMS_RATE_LIMIT_PER_MINUTE`, and a picture is not
  counted as a call to TMDB's API. `tmdb` stays the default; see
  docs/relays.md.
- The relays' feeds of changes name the works changed here — a lock put on
  or lifted, something added or taken out by hand, a refresh that changed a
  value — after the service's own, on their first page: TMDB's
  `/3/movie/changes` and `/3/tv/changes` by TMDB id, in the window asked;
  TheTVDB's `updates` by TheTVDB id, as TheTVDB writes a record of it, since
  the instant asked and fourteen days back at the most. A client that keeps in
  step by them — Yamtrack by TMDB's, Jellyfin's plugin by TheTVDB's — fetches
  a work corrected here at once rather than at its next full refresh. When
  the service fails, the feed fails with it, so that the client asks the same
  window again.
- The NFO export writes an anime's AniList and MyAnimeList ids, as
  `<uniqueid type="anilist">` and `<uniqueid type="mal">`, after the others
  and never as the default: Jellyfin's AniList plugin then reads that entry
  rather than searching by title. A work filed under several entries is
  given the oldest of each, the first season far more often than not, since
  a reader keeps one id of a type. Episodes carry neither.
- `.github/workflows/watch.yml`: every Monday, and on demand, what this
  server imitates, relays or downloads is read against a snapshot kept in
  `scripts/watch/snapshots/` — AniList's schema (every field, argument and
  value of the types this server's queries, its relay and six known clients
  read, and all of `Query` and `Page`), the keys of Skyhook's documents under
  `/v1/tvdb`, `/v2/tvdb` and `/v2/tmdb` and the last change to Sonarr's
  client of it, the version of TheTVDB's swagger with the last commit and the
  open pull requests of `thetvdb/v4-api`, the date and the OpenAPI definition
  of each page of TMDB's reference, and the keys of the anime list's entries.
  A run fails when one of them moved, or when the anime list or the database
  it is made from has not been updated for 21 days, and its summary says
  which, with the deprecated fields still read (`Media.averageScore`,
  today). It reads with no secret, GitHub's API with the run's own token, and
  writes nothing. `python3 scripts/watch/watch.py` runs it from a checkout;
  CONTRIBUTING.md, "Upstream watch", says how to take a snapshot again.
- The TMDB relay can answer the works this server holds itself
  (`tmdb.relayMode = local-first`, on *Opening & APIs*): a film's or a
  series' document and what is appended to it — the older `releases`,
  `trailers` and `casts` included — each part asked on its own, a series'
  seasons and episodes in TMDB's own numbering, each episode with the
  guests, director and writers the catalogue keeps of it, `find`, and the
  catalogue's works first on a search's first page, in TMDB's shape, from
  the catalogue with its locks and translations, and from TMDB's own
  document of the work for what the catalogue does not keep. No TMDB key is
  needed for them.
  Where to watch, reviews and the like are still asked of TMDB where it
  knows the work. `relay` stays the default.
- TheTVDB's relay can answer the works the catalogue holds itself
  (`tvdb.relayMode = local-first`): a series' record, its translations, its
  pictures, a page of its episodes in any order it holds, its seasons and
  episodes, a film's record — written in TheTVDB's shape from the catalogue
  and from TheTVDB's own record of the work, as last fetched, without asking
  TheTVDB or needing its key. A series TheTVDB does not know — one TMDB
  alone lists, a Fan-Kai, one entered by hand — is answered under the number
  Sonarr keeps it under, its seasons and episodes under negative ids. A
  search lists the works the catalogue finds before TheTVDB's results.
  `ams_relay_local_total` counts what both relays answered so.
- A series' `tvdb_id` in TMDB's ids is the number Sonarr keeps it under,
  made up where TheTVDB has none: Seerr hands a series entered by hand, or
  one TMDB alone lists, to Sonarr under a number Sonarr's metadata answers.
  The relay fills a `tvdb_id` TMDB leaves null for a series held here.
- TMDB's picture gate serves a picture of another source, or one uploaded,
  kept in the media store, under its key: what a document written in TMDB's
  shape names it by when TMDB's clients are sent to this server for
  pictures.
- TMDB's own numbering of a series is kept beside TheTVDB's, as an order,
  `tmdb-aired` ("TMDB (aired)"), written at every refresh that reads TMDB's
  seasons, and read from TMDB the first time a client asks for a series in
  it that no refresh has kept it for. Each of its places names the episode
  the series holds for it — the one of the same TMDB id when the two aired
  the same day, else the one episode held that aired that day — or carries
  TMDB's record of it. It is offered on the site and to Plex, as Plex's
  TMDB agent offers "TheMovieDB (Aired)", not among the season types of
  TheTVDB's documents, and can be frozen as the aired numbering as any
  order can. Who numbers a series does not change: TMDB does in TheTVDB's
  place only after `numbering.fallbackAfter` silent refreshes.
- Skyhook's TMDB edition, `/v2/tmdb/shows/{language}/{id}/{seasonType}` and
  `/v2/tmdb/search`, which the real service serves and Sonarr v5 does not
  call yet: a series by TMDB's id — a Fan-Kai or a series entered by hand by
  the id Sonarr knows it by — numbered by TMDB (`default`), each episode by
  its TMDB id, TMDB's episode groups as season types under their bare ids,
  in the real service's shape. A type the series has not is answered in
  `default`, where the real service sends no episode; a series TheTVDB
  numbers whose TMDB numbering cannot be read is a `502`, which Sonarr asks
  again on. `scripts/e2e-skyhook-v2.sh` and the weekly parity run compare
  it with the real service.
- The model keeps what TMDB's and TheTVDB's answers carried all along
  (migration 0048): networks and companies, and TMDB's keywords, as things
  of their own with their ids, logos and countries; every video, the chosen
  trailer unchanged; the whole crew, each credit with TMDB's department and
  job, up to `tmdb.crewLimit` (30) — the crew beyond directing, writing and
  production without portraits; TMDB's pictures with their language, size
  and votes, up to `tmdb.imageLimit` (5) of each kind, the best of each
  useful language first; a season's title and synopsis, and a person's
  biography, in every language TMDB has them in. Works held gain them at
  their next refresh. Radarr is given each crew member's department and job.
- The season chart shows the AniList and MyAnimeList entry that premieres in
  the quarter beside the season it belongs to — the second half of a split
  season among the series carrying on — placed on the season's episodes by
  the anime identifier list and described from them: its part, episodes,
  days, status and next episode. `describe=true` adds MyAnimeList's
  description of each, which the site asks for only when the reader opens
  it.
- A work's page lists its whole crew a department at a time, every video its
  sources list — the trailer chosen first, a YouTube one played in place only
  once asked for — and its networks and companies with their logos and their
  countries. Each company and each of TMDB's keywords has a page of its own,
  `/company/{id}` and `/keyword/{id}` (`GET /api/v1/companies/{id}`,
  `/keywords/{id}`, open to visitors where the catalogue is), and the
  catalogue is filtered by them (`company=`, `keywordId=`). A person known
  only for their crew work has a tab of it.
- *Opening & APIs* chooses what the TMDB and TheTVDB relays answer themselves
  (`tmdb.relayMode`, `tvdb.relayMode`), and the settings take how much of
  TMDB's crew and pictures a work keeps (`tmdb.crewLimit`, `tmdb.imageLimit`).
- The task `refresh.replay` fills into every work, from the answers kept with
  it and without asking anybody, what this version keeps that earlier ones
  let go: networks and companies, TMDB's keywords and videos, the pictures'
  languages and sizes, the crew's departments and jobs.
- MyAnimeList is asked for how many episodes an entry is to have, how far it
  has aired, its type, what it was adapted from and the entries related to
  it, which describe each season and cour of an anime series.

### Changed

- The relays go through the server's own door to each service: as many
  calls at once between them and the server's own fetches — sixteen to TMDB,
  eight to TheTVDB, four to AniList — and one pause for all when the service
  answers `429`, or `503` with `Retry-After`, whoever met it. A relay never
  waits that pause out: it answers with what it kept, or `429` with the
  seconds left in `Retry-After`, where it asked the service again. A
  client's AniList query is never spaced out as the source's fetches are.
- The relay space keeps a document a week, where it kept a day, so that it
  can stand in for its service. What it serves as fresh is unchanged, but
  for TMDB's feeds of changes, kept for hours by mistake and now a quarter of
  an hour, and AniList's genre and tag lists asked alone, half a day where
  they were an hour. A relayed document kept on the cache server by 0.12 is
  forgotten at the upgrade.
- A path of TMDB's v4 API other than a public list — an account's lists,
  ratings and watchlist, which Radarr's *TMDb User* import list asks for — is
  refused in TMDB's own shape, `{"success": false, "status_code": 3,
  "status_message": …}`, the message naming this server, its version and its
  public address, where it was this server's bare `403`. Nothing is made up
  in an account's place.
- A TheTVDB client signing in with its own key has TheTVDB asked with the
  key and its PIN alone: what Kodi's scraper writes beside them — its user's
  gender, year of birth and a device id — is no longer handed on.
- With no TheTVDB key of its own, the server still signs in a client that
  brings a key issued here, and answers the pages it answers itself — an
  order kept here or frozen, `altdvd` and `alttwo` from what was read — where
  it answered `503` to the sign-in and to every page. Whatever only TheTVDB
  can answer is still `503`.
- The TheTVDB relay hands a client's `If-None-Match` and
  `If-Modified-Since` on only with the client's own token: a request asked
  with the server's, kept and shared, goes without them.
- AniList is asked for `weightedScore`, which replaces the deprecated
  `averageScore` it is the same figure as; `averageScore` is read when the
  first is missing. Should AniList stop knowing either field, the query it
  refuses for it is sent again without it, and so is every later one, where
  every AniList fetch would have failed.
- AniList's relations are asked for in their third version, which adds
  `SAME_UNIVERSE`: a work set in the same universe is kept under that kind,
  shown as *Same universe* after the works sharing a character and before
  the others.
- The MCP server stays off until an administrator switches it on, and now
  says why beside the switch: switched on, it hands agents — large language
  models — the catalogue, TMDB's titles, overviews and credits included,
  which TMDB's API terms forbid using in connection with an AI application
  (§1.C) and count as commercial use in an LLM chatbot (§2.A). While it is
  on, the server writes the same warning to its log at each start. The
  documentation no longer says that nothing is handed to a model.
- The documentation of the search says what the code does: a series search
  merges the catalogue's results and TMDB's every time, and asks TheTVDB,
  then Skyhook, only while nothing is found.
- The AniList relay writes more of what was corrected here: the titles
  hidden here leave an entry's other names, a locked adult flag and main
  studio are written, and an entry that is one cour of a work takes the
  dates, status and next episode its corrected schedule gives, and what the
  work's locked status and dates say of it. A locked title and synopsis go
  into the entry that is the whole work alone, where every entry of it took
  them: one of its seasons or cours keeps AniList's name, and a client lists
  each season under its own.
- Hiding a crew credit hides every crew job of that person on the work, in
  the TMDB relay's answers too; their directing, writing and producing
  credits stay.
- A season's title and synopsis are in the language asked where TMDB gave
  them in it or somebody wrote them for it: on the site, in Plex, and — its
  name — in Sonarr v5's Skyhook, whose TMDB edition now names a season
  wherever TMDB cuts it as the series is, where it named one only when the
  whole numbering was the series' own. A person's biography on the site is
  in the reader's language too.

### Fixed

- A series TMDB numbers apart from TheTVDB — *One Piece*, many an anime split
  by cour — had TMDB's episodes paired with TheTVDB's by number. Past the
  first place they part, each episode took another's TMDB id, and with it
  that episode's synopsis, still, rating and runtime where TheTVDB had none,
  its texts in other languages, its place in TMDB's episode groups, and the
  locks the TMDB relay writes into it. TMDB's episodes are now paired by the
  day each aired where their numbers disagree with it: of *One Piece*'s
  1,242 episodes, 1,201 take a TMDB id, every one the episode of its date,
  where 1,194 of TMDB's are numbered otherwise.
- The seasons of such a series fared the same: TMDB's sagas of *One Piece*
  lent TheTVDB's arc of the same number their name, synopsis, first day,
  TMDB id, pictures and names in other languages. A season of TMDB's lends
  them only where its episodes, paired by the day they aired, are that
  season's and no other's.
- Two works entered by hand before each was drawn a number of its own may
  make one. Skyhook's and TheTVDB's dialects answered the first alone under
  it, but TMDB's search and `find` listed both, so a client could add the
  later one under the first's number; they answer the first alone too.
- The seasons and episodes asked with a series' TMDB document
  (`append_to_response=season/1,season/1/images,season/1/episode/2`) take the
  locks and lose the posters hidden here, as the same documents asked on
  their own do: Kodi's TV scraper and Yamtrack read seasons that way, and
  were given TMDB's text.
- Seerr's TheTVDB option could not sign in through the relay: it names its
  key `apiKey`, which was refused with `400`. Either name is taken; a
  sign-in that names both is refused.
- A page of episodes answered here linked to itself as `/v4/v4/…`; its
  `self` is the path and query asked, less a key for this server.
- The AniList relay kept an hour, and served to every caller, what AniList
  answered about somebody when nobody signed the query: a page of users,
  mutual followers, likes, activity replies, forum threads and comments,
  reviews, a user's AniChart settings, who submitted a staff entry, and what
  a user recommended or a viewer's own list picked. Checked against AniList's
  schema, none of it is kept, shared with another caller or served stale any
  more.

## [0.12.0] — 2026-10-31

### Added

- What the process holds in memory, in the metrics: `ams_memory_heap_bytes`,
  the bytes the program holds from its allocator, counted as they come and
  go; `ams_memory_resident_bytes{kind}`, `ams_memory_resident_peak_bytes`
  and `ams_process_threads`, what the kernel keeps resident for it; and its
  cgroup's account, of which `ams_cgroup_memory_working_set_bytes` is the
  figure `docker stats` shows, beside the ceiling, the charge by kind and how
  many times the ceiling was reached. `ams_cache_bytes` counts the pictures'
  copies made in the last minute too (`copies`). The kernel's figures are
  read on Linux alone; see docs/monitoring.

### Changed

- The image has its allocator give back what it frees at once, and in pages
  of the system's own size (`MIMALLOC_PURGE_DELAY=0`, `MIMALLOC_ALLOW_THP=0`):
  under a library's import the server held half of what it did, for some
  15 % more of its CPU. Either is undone on the container; see
  docs/perf/memory.md.
- A JPEG's placeholder is drawn from the picture decoded small — an eighth
  of its sides or a quarter, by the decoder's inverse transform — where it
  was decoded whole, then held again as RGBA: one of TMDB's posters of
  2000×3000 takes 0.7 MB to prepare where it took 42, a progressive backdrop
  half of what it took, for the same sketch. A picture a WebP copy is made
  of is decoded whole, as before.
- On PostgreSQL, each connection keeps the two dozen statements it runs
  most, prepared once, where every query was parsed and described anew: a
  missing number is bound as the double PostgreSQL holds it as, the fault
  of sqlx's the cache had been switched off for. Under a library's import
  PostgreSQL spent 30 % less CPU and held half the memory; sqlx's own
  hundred spared it no more, for 20 MB of the server's memory against 8.
  An address that says `statement-cache-capacity` keeps its own size.
- The Rust crates are at their newest releases a week old or more, within
  their ranges: `redis` 1.8, `uuid` 1.29 and `utoipa-swagger-ui` 10.0.2
  among them.
- So are the interface's `@tanstack/react-query` 5.104.5,
  `typescript-eslint` 8.72 and Vite 8.3.5, the documentation site's Astro
  7.4, which wants Node 22.22 at least, and the workflows' actions.
  `react-router` stays at 8.4: 8.5.0 declares a `document.startViewTransition`
  the DOM's own type cannot take, which 8.5.1 mends.
- The image's interface is built on Node 26, the LTS line since 28 October
  — Node 24 is in maintenance — and its server with Rust 1.99; CI runs
  Node 26 too, and `@types/node` follows it.
- Building from source takes Rust 1.95, where it took 1.94: `parking_lot`
  0.13 asks for it, whose locks wake the thread waiting on them once they
  are let go of, not before, and change hands sooner when several threads
  want them. The crates that bring its 0.12 along — sqlx, moka,
  object_store and governor among them — keep it until they move on.
- `compose.multi.yaml` fronts the clients' door with HAProxy 3.4, the LTS
  line maintained until 2031, keeps its cache in Valkey 9 and its media in
  Garage v2.5.0. A Garage node that has run 2.5 cannot go back to an older
  release, and a bucket's lifecycle is now read and changed with a key that
  owns it alone — the server never asks for it. The Valkey that
  `compose.yaml` and docs/caching.md describe is 9 as well.
- `compose.integration.yaml` runs Seerr, which carries Jellyseerr on: the
  `fallenbagel/jellyseerr` image is deprecated. Seerr moves a Jellyseerr
  configuration over on its first start, and the stack keeps the volume's
  name for it; the port is `SEERR_PORT`.

### Fixed

- On PostgreSQL, every query left its prepared statement in the session for
  as long as the connection lived: with the statement cache off, as the
  server had it, sqlx names each statement it prepares and never closes it.
  A library's import grew each of PostgreSQL's connections to some 800 MB,
  and the simplest statements waited minutes to be parsed. The cache is on
  again (see Changed); an address that switches it off
  (`statement-cache-capacity=0`) has its statements let go of as each
  connection returns to the pool.
- Storing a work held each provider's answer twice while it was merged and
  written: parsed, and a parsed copy for the snapshots. The snapshots are
  kept as the text they are written as, and the answers let go of: a series
  of ten thousand episodes peaks at 123 MB where it took 210.
- The anime identifier list is read an element at a time: read whole as
  documents first, its seven and a half megabytes took the server's memory
  to 150 MB at every start it was due, where it now reaches 105.

### Security

- `utoipa-swagger-ui` 10.0.2 builds the Swagger UI with `zip` 9, past
  RUSTSEC-2026-0367 to -0369: `cargo audit` and `cargo deny` no longer set
  them aside.

## [0.11.1] — 2026-10-26

### Changed

- Building the image keeps its compiled dependencies across a change of
  version: the layer they are compiled in is made from `Cargo.toml` and
  `Cargo.lock` with this project's own version set aside, so a release, or a
  local build after one, no longer compiles six hundred crates again.

### Fixed

- Sonarr's and Radarr's searches list the works for adults the catalogue holds
  wherever the server shows adult titles (`adult.mode` set to `visible`), as
  they always listed those TMDB knows: a series or a film for adults entered
  by hand, which TMDB cannot bring back, was never listed. A client whose own
  policy refuses adult titles (`adult.clientPolicy` set to `deny`) is now
  listed none, TMDB's included.

## [0.11.0] — 2026-10-26

### Added

- The image builds with `--build-arg CARGO_PROFILE_RELEASE_LTO=thin` on a
  machine short of memory: the whole-program optimisation the published image
  is made with wants some 4 GB at its last step, more than a Docker VM shared
  with other containers may have. A build from source takes the same
  variable; CI and the published image are unchanged.
- A **Reading** panel on the profile page: whether the posters of works for
  adults are shown as they are or veiled, kept with the account
  (`reader.adultPosters`) so the choice follows it from one browser to the
  next. The switch in the bar's *Language and reading* menu is the same
  choice for whoever is signed in, and stays this browser's for a visitor.
- Turning the WebP or the AVIF copies off, while some are kept, asks whether
  to delete them too. `DELETE /api/v1/media/variants/{format}` deletes every
  copy of a format once it is off, in the background, which the Media page
  follows (`purging` in `GET /api/v1/media/status`).

### Changed

- The WebP copies are off until `media.webp` is set: the pages are given the
  pictures themselves — with an AVIF `<source>` over them where the night's
  copies reach as wide — and an address of a WebP copy answers the copy kept
  or sends to the original, making none. A server that wants the lighter
  pages turns them on, on the Media page. `media.variants` prepares the
  placeholders, and the first copies only while the WebP copies are on;
  `GET /api/v1/auth/options` says whether they are (`webp`).
- The front page no longer offers an administrator to write a programmer's
  note there: the administration's page writes it, as do the pages of a
  selection, a genre, a network, a year and a decade.
- Radarr's search leaves out the films it could not add, those without a
  TMDB id that were not entered by hand. A `tvdb:` term from Sonarr resolves
  every id this server gives, those made of a TMDB id or a Fankai one too.
- An administrator's own page among the accounts no longer offers to reset
  their password, which the server refuses there, and points to their account
  page instead. Closing every session of their own there asks first, since it
  ends this one too.

### Fixed

- A work entered by hand reaches Sonarr and Radarr. It is given a number of
  its own, from 1,000,000,000 up, worked out from its catalogue id so that it
  never changes: Sonarr's searches list it under that number and its lookups
  answer it, Radarr takes it as the film's `TmdbId`, and the change
  notifications and the seeding find it by it. Fankai's numbers end at
  999,999,999. Plex was given such a work whole already: an agent that also
  lists Plex's own provider lets Plex guess it by its title, which
  [docs/plex.md](docs/plex.md) explains.
- Signing out, or changing one's password, shows a visitor at once: the bar
  kept the account's *Admin* until the page was reloaded. So does closing
  one's own sessions, or untying one's own account from the identity
  provider, from the administration. A session that ends somewhere else — it
  runs out, or is closed from another browser or by another administrator —
  is noticed at the next request it is refused, or when who is signed in is
  next asked: the interface then forgets the account and shows a visitor.

## [0.10.0] — 2026-10-25

### Added

- The tagline in every language TMDB describes a work in. `media_translation`
  carries it (migration 0035), and it is laid over the work as the title and
  the overview are — by the native API's `language`, Sonarr's and Radarr's
  answers, the `.nfo` export and the Kometa file — a tagline locked for one
  language standing over TMDB's in it. Plex is given the tagline in the
  language it asks for when the catalogue holds one in it, where it was given
  none outside the stored language.
- A work's copy of TMDB's answer is six months old at the most, as TMDB's
  terms of use ask. A work refreshed longer ago than 180 days — an ended
  series kept for a year, or ten — is given a light refresh by the sweep,
  after the works that are due and within the same batch: TMDB alone, as a
  sync asks it, the other sources keeping what they last gave; the run's
  entries say which works were refreshed so. `refresh.ttlContinuing` and
  `refresh.ttlEnded` say it in their description, and the Settings page says
  it when either is set past six months.
- Each source's terms of use, in a line with a link, on Administration ›
  Sources; `docs/sources.md` says what the server does with each source's
  data, and what it never does.
- The editor's Seasons tab lists every picture attached to a season, the
  hidden ones struck through with a way to show them again, and hides a
  source's picture as the Artwork tab hides the work's own: a season's
  hidden picture could be shown again by the API alone.
- Sonarr v5 is offered TheTVDB's two further alternate orders, `altdvd` and
  `alttwo` ("Alternate DVD Order", "Alternate Order 2"), which TheTVDB's own
  episodes endpoint answers empty for (thetvdb/v4-api#340): when it does,
  the order is read season by season from each season's own record, one
  call a season, as the real Skyhook serves it.
- `.github/workflows/parity.yml`: every Monday, and on demand, the real
  Skyhook's second edition is set beside this server's for four real series
  by `scripts/e2e-skyhook-v2.sh`, and any difference that is not an addition
  fails the run. The Office (US) joins the script's default series for its
  two alternate orders: a season type the real Skyhook offers and this
  server does not is a failure, The Office's "Superfan Order" included. It
  needs the same repository secrets as the end-to-end job, and stands aside,
  saying so, without them.
- `docs/sonarr-radarr.md` says what happens when Sonarr is upgraded to v5 —
  every series refreshed once, the requests coalesced, the limit per address
  and how to raise it for the day — and tells "not found" from "not
  answered".
- A key with the new `metrics` scope reads `GET /api/v1/admin/metrics` and
  nothing else — not the catalogue, not the settings, not the other keys, on
  any surface — so what sits in Prometheus's configuration file can read the
  figures and no more. Made under **Keys & network** by ticking *Scrape*; a
  person's own key cannot carry the scope. An administrator's key reads them
  as before.
- Every request is given an id — sixteen random bytes in hexadecimal, a
  trace id's shape — answered in `x-request-id` and written beside every
  log line the request produces, at every `AMS_LOG` level (`request_id` on
  the request span, which the JSON format files under `span`). The
  `x-request-id` a proxy in `AMS_TRUSTED_PROXIES` sends is kept, so its log
  and the server's name a request alike, and its `traceparent` names the
  request when it sent no id; anybody else's is replaced.
- CI measures how much of the crate the tests reach (`cargo llvm-cov`),
  informatively: the summary is in the job's log and `lcov.info` is kept a
  week as an artifact. It never fails the run.
- **Backups.** The server makes archives of itself — the whole database as
  one SQLite file, which restores on SQLite and on PostgreSQL alike, and,
  when asked, the media kept on disk — named for when and why they were
  made, `ams-20261019-020000-scheduled.tar.zst`, with a manifest that says
  the version and the last migration that made them, the engine read and
  each file's SHA-256. Weekly by default, the schedule's four newest kept
  (`backup.schedule`, `backup.keep`, `backup.includeMedia`; migration 0036),
  in `AMS_BACKUP_DIR` — `backups` beside the SQLite database, `/data/backups`
  in the image — or, among several instances whose media are in a bucket, in
  that bucket under `backups/`. With `AMS_BACKUP_PASSPHRASE` set, each
  archive is encrypted as age writes it (`….tar.zst.age`): an archive holds
  every account's password hash, every key's and the webhooks' secrets.
  **Administration › Backups** lists them, makes one now, downloads, deletes
  and restores them; the task `backup.run` is on the Jobs page, the
  dashboard says when the newest archive is older than twice the schedule,
  `/api/v1/admin/health` carries `lastBackupAt`, a scrape
  `ams_backup_age_seconds`, and the webhooks are told `backup.completed` and
  `backup.failed`.
- Restoring an archive from the Backups page makes an archive of the
  database first, then answers every request, on every door, with 503 —
  `/health` aside — until the rows are copied, in one transaction: a restore
  that fails leaves the database as it was. An archive of a later version or
  migration is refused before anything is touched; an older one is brought
  up to this version's migrations first. The audit trail records
  `backup.restored` and `backup.deleted`.
- Before a start applies a new version's migrations, the database is
  archived as the version before left it (`ams-…-upgrade-m0037.tar.zst`,
  without the media), the two newest kept apart from the schedule's
  (`backup.keepUpgrades`): always on SQLite, on PostgreSQL unless
  `backup.beforeUpgrade` is turned off. An archive that cannot be made stops
  the start; `AMS_BACKUP_BEFORE_UPGRADE=false` starts without it.
  `migrate run` does the same.
- A command line beside the server: `backup`, `restore` — refused while a
  server holds the database, which it does from its start, by a lock beside
  an SQLite file or an advisory lock on PostgreSQL —, `user
  list|create|reset-password|set-admin`, `keys create`, `locks
  export|import`, `config check`, `migrate status|run` and `version`, beside
  `healthcheck` and `transfer`; with no command the binary serves, as
  before. What changes accounts, keys or locks goes through the server's own
  API in the process, as `client:command line`, with the interface's checks
  and its audit trail; a password is read from standard input or asked for,
  never taken as an argument. `docs/cli.md` gives the `docker exec` and
  `docker compose run` forms the distroless image needs.
- **A series' orders are orders of their own** (migration 0037): each has
  the key a client asks for it by, its kind, where it was read and the name
  it goes by, and each of its places names an episode the work holds or
  carries the record its source gave of one it does not. An order TheTVDB
  files apart from the aired episodes is served whole — The Office's
  "Superfan Order", 194 extended cuts that are episodes of their own on
  TheTVDB, or a DVD's hour-long cut of two aired parts — where its places
  named aired episodes or nothing. TheTVDB's orders go by the series' own
  name for them ("Superfan Order", "Netflix Order"). The orders 0013 kept
  are carried over, and each series that had one is refreshed at the next
  sweep, which reads its orders as they are now. Two orders of one name are
  told apart in Sonarr's and Plex's lists by the source of the one not
  numbering the series — *Superfan Order (TMDB)*.
- TMDB's episode groups are orders beside TheTVDB's: listed with the series,
  read by the refresh that lists them, four at a time — the editor and a
  season's page ask TMDB nothing — offered to Sonarr v5 and Plex under
  `tmdb-` and the group's id. A group that is the same order as one
  of the source numbering the series, and holds no more episodes, is not
  offered: that one stands for it. `docs/sources.md` says which.
- Orders made here, in the editor's Seasons tab: made empty or from
  another — the aired one, TheTVDB's, a TMDB group — named, their places
  moved up and down and renumbered, and given episodes of their own the work
  does not hold, served under TheTVDB's id when they carry one and a stable
  negative one otherwise. Sonarr v5 and Plex are offered them under `ams-`
  and their name. Through the API: `POST /items/{id}/orders`, `PUT` and
  `DELETE /items/{id}/orders/{key}`; the audit trail says `order.created`,
  `order.updated`, `order.deleted`.
- An order can be frozen as the aired numbering, and thawed
  (`POST`/`DELETE /items/{id}/orders/{key}/freeze`; `order.frozen`,
  `order.thawed`): Sonarr v4 and v5 asking for the aired order, Plex with no
  order chosen, Jellyfin through the TheTVDB relay — its pages of episodes
  and a series' record with `meta=episodes` — and the `.nfo` export are
  served it, an episode that airs later keeping its aired numbers where the
  order leaves them free, and an episode of the order's own given one id by
  Sonarr v4 and v5 alike. It is how a series that has files in Sonarr v5 is
  given another order, which Sonarr will not change on it (Sonarr#9055);
  the dialog says what it does to XEM's mappings and to the files Sonarr
  matched. A frozen series' `tvshow.nfo` carries `<displayorder>`, and the
  group's id for a TMDB group; a special an order places among the seasons
  is written with Kodi's `displayseason` and `displayepisode`.
- TMDB numbers a series TheTVDB has stopped answering for, after
  `numbering.fallbackAfter` refreshes in a row — three unless set, twenty
  hours apart at the least, `0` never — each episode keeping the TheTVDB id
  it had, until TheTVDB answers again. The audit trail says
  `item.numbering_fallback` and `item.numbering_restored`, a notification
  destination that wants `numbering.fallback` is told, Sonarr v5 is sent
  `metadataSource: tmdb`, and the work's page and its editor carry a banner
  with **Back to TheTVDB** (`POST /items/{id}/numbering/restore`). A
  numbering frozen meanwhile stays TMDB's until it is given back by hand.
- A season's page offers every order of the series, TMDB's groups and those
  made here among them, names apart two that share a name by their source,
  and marks an episode the order carries as its own.
- `docs/api.md` says what 1.0 promises, and how something goes: under
  `/api/v1` a documented field keeps its meaning and its type, whatever is
  added can be ignored, and whatever goes is announced a minor ahead —
  under *Deprecated* here, `deprecated` in the OpenAPI document, a
  `Deprecation` header on the answers that still carry it; Sonarr's,
  Radarr's and Plex's surfaces are served for as long as they read them,
  and change only as they do; setting keys and `AMS_*` variables keep their
  names, a renamed one read a minor longer with a warning; migrations only
  go forward. `CONTRIBUTING.md` says what to write where when something is
  deprecated, and when it goes.
- **Each work keeps a journal** of what changed in it, value by value: every
  field a refresh, a sync or a person changed — of the work, of a season, of
  an episode, of a credit, a picture or a title a lock names — with what it
  held, what it took, when, why (`refresh`, `sync`, `fallback`, `lock`,
  `unlock`, `revert`, `edit`, `import`) and who: a person, a key, a source,
  or both when a person asked the sources again (migration 0038). A refresh
  writes what it changed at once and nothing when it changed nothing; of a
  series' episodes the journal follows the title, the overview, the air
  date, the runtime and the still, and an episode that moved is one change
  of its numbers. It is the editor's new **Journal** tab, filtered by field,
  by who and by a period, and `GET /api/v1/items/{id}/changes`; kept a year
  unless `history.keepDays` says otherwise, `0` for ever.
- *Revert to this value*, beside a change in the journal, locks the field to
  the value it held before it — through the locks' own route,
  `"cause": "revert"`, which the audit trail and the journal say; what a
  source gave is never written back over its copy.
- Under a field locked in every language, the editor says what the sources
  give now when it is something else — *TMDB now says: …*, and *changed
  since the lock* when a source moved it after the lock was set — with
  *Take this value*, which lifts the lock. The dashboard counts the works
  with a lock their source moved under, the catalogue filters them
  (`?missing=divergingLock`), and `GET /api/v1/items/{id}/provenance`
  carries them under `diverging`.
- The editor's refresh shows first what it would change: the sources are
  asked and merged as a refresh asks and merges them, nothing is written,
  and every value it would write over is listed with what it holds and
  would hold — the locked ones are not, since no refresh reaches them. A
  field ticked is locked as it stands before the refresh runs.
  `POST /api/v1/items/{id}/refresh?dryRun=1`, and the sync's, answer the
  same and write nothing.
- After **Change a field…** over a selection, *Undo* is offered for eight
  seconds, longer while the pointer or the focus rests on it: each work is
  put back as its journal says it was, the lock it held or none
  (`POST /api/v1/items/{id}/changes/undo`), and one changed since by
  something else is left as it is.
- The audit trail and a work's journal are downloaded whole, under the
  filters of their page, as a CSV a spreadsheet opens or as JSON
  (`?format=csv`, `?format=json`): buttons on **Audit** and in the
  **Journal** tab. A cell a spreadsheet would take for a formula — a refused
  sign-in's typed name included — is written so it is not.
- A work's page on a phone keeps a bar along the foot of the screen — where
  to watch it, its trailer, its address — in place of the site's own, and a
  row of its sections under the bar at the top that follows the reader down
  the page. The rest of a long cast, the other names, the keywords and the
  identifiers past the first few are folded, and the browser's find in page
  unfolds them on a match (a `<details>` where the browser cannot).
- The schedule's month is a table a screen reader walks by weekday and
  week, its days named in full, each episode's hour a `<time>`, small
  posters in the days wide enough to hold them; a list of the month's days
  is a press away; and an episode opens a look at itself beside the day —
  what it is, when, where, the way to its page — rather than leaving the
  month.
- Keys: `/` to search, `g` then `b`, `c` or `s` for the catalogue, the
  schedule or the season chart, `r` for a work at random, `t` for today in
  the schedule, and `?` for the list of them. None fires while something is
  being typed. The arrow keys move between the cards of a grid or a shelf
  of posters, by where the cards are drawn; Tab still stops at each card.
- Read the catalogue's texts in another language than the interface's:
  "Read texts in…" in the language menu passes the chosen language on every
  read of the catalogue — titles and synopses where a translation is held —
  and leaves the administration alone.
- Posters of works for adults — marked so, or rated 18 and over — are
  blurred until pressed, or until "Show adult posters" is turned on in the
  language menu; the front page never features one for a reader who has
  not.
- A work's page carries schema.org's description of a `Movie` or a
  `TVSeries` — name, poster, synopsis, release, genres, director, rating —
  for search engines, only while the site is public.
- The front page says what is new rather than what the catalogue holds:
  what airs this week, the series back this week, the selections, the
  season's new works and the newest arrivals with a trailer — and its
  featured picture steps back and darkens as the page is scrolled past it,
  where the browser drives animations by scrolling and the reader allows
  motion.
- A reader whose system asks for more contrast gets it: the quietest text
  rises to the tier above it, the hairlines become edges a field can be
  found by — 3:1 against every surface — and the grain and the washes go.
  Under forced colours (Windows' contrast themes) buttons, choices, chips,
  lamps and switches keep an edge in the system's button colour, a chosen
  option and a switch that is on wear its selection colours, and the
  score's arc and a missing poster's stand-in keep their drawing.
- A button that shows only a glyph says its name beside it, to a pointer
  that rests on it and to the keyboard that reaches it, where the browser's
  own tooltip came late and never to a keyboard.
- The installed app's icon carries the number of episodes airing today
  while the app is behind another, and drops it when the app comes back: no
  notification, no permission, nothing sent.
- `frontend/e2e/vitals.spec.ts` measures the Core Web Vitals of the front
  page, the catalogue, a work and the season chart, and holds them to
  Google's "good": LCP within 2.5 s, CLS under 0.1.
- **A search that ranks, and forgives.** A term is found in every name a
  work goes by — its title, original title, sort title, each translation's
  and each alternative title, and the titles locked by hand — whatever its
  accents, its case and its punctuation, in the people the credits name and
  in the episodes' titles, from one index both engines read (`search_doc`,
  migration 0039; SQLite's FTS5 trigram table, PostgreSQL's `pg_trgm`).
  What it finds comes in order: the name that is the term, then one that
  starts with it, then one with a word that does, then one that holds it,
  the better known first among those alike; a year at the end of a term
  puts that year's work first. When the letters find nothing a term was
  typed to find, the names sharing most of its trigrams are offered:
  `breking bad` finds Breaking Bad.
- `GET /api/v1/search`, the search box's: works, people and episodes, each
  kind ranked on its own, a work with the other title it was found by. The
  command palette lists the three kinds under their headings — an episode
  as `S05E14 — Ozymandias`, opening its page; somebody credited, opening
  theirs — and `@` looks for people alone.
- The catalogue's further filters, in a "More filters" sheet: a person
  credited (a TMDB id, or a name whatever its case and accents), a keyword,
  a running time, the country a work was made in, the rating the reader's
  country gives it, the collection a film belongs to; and the orders by
  running time, by when a series last aired and by how many episodes it
  has. The API takes them as `person`, `keyword`, `runtimeMin`/`runtimeMax`,
  `country`, `certification` (with `region`), `collection` and
  `sort=runtime|lastAired|episodes`; `GET /api/v1/facets` adds the
  countries and the ratings to choose from.
- The task `search.rebuild` writes the search index again from the whole
  catalogue, the search answering throughout.
- Two records of one work are found, merged and taken apart again. Two
  films, or two series, are proposed as one when they are filed under one
  identifier elsewhere — TMDB's, TheTVDB's, IMDb's, AniList's,
  MyAnimeList's or Fan-Kai's, held or last said to be theirs — or under one
  title a year apart at the most; a film and a series under one IMDb id are
  pointed out, and never merged. The dashboard counts them, *N works look
  like another one*, and leads to the catalogue narrowed to them
  (`missing=duplicates`), each row naming the other; *Not the same work*
  sets a pair aside for good. `GET /api/v1/admin/duplicates`,
  `POST /api/v1/admin/duplicates/dismiss`.
- **Merge…**, from a row of the catalogue or from a pair, sets the two side
  by side and keeps the record its sources fill over one entered by hand,
  which nothing refreshes; then the one somebody put something into by hand,
  else the one filed under more identifiers, else the older — unless told
  otherwise. Each field that differs can be kept from either side, a value
  taken from the other locked. One transaction moves seasons, episodes,
  pictures, credits, titles, translations, ratings, orders, places in
  selections and the journal onto the kept work, its own standing wherever
  both hold the same; the other stays as a switched-off record no list
  shows, and its id, its slug and its identifiers answer with the kept work
  for good: on the site, which puts the kept work's address in place of the
  old one, in the API, and to Sonarr, Radarr and Plex, each answered under
  the id it asked by. A write under the old id is refused with `409`
  (`work_merged`), naming the kept work. The journal (*Merge*), the audit
  trail (`item.merged`) and, with `arr.pushRefresh`, Sonarr or Radarr hear
  of it (migration 0040).
- A merge is undone from the kept work's editor for `merge.undoDays` days —
  14 unless set, `0` for never: the record comes back as it was, what
  changed on the kept one since stays, and the two are not proposed again.
  `POST /api/v1/items/{id}/unmerge` (`410` past the window),
  `GET /api/v1/items/{id}/merges`.
- People, each a record of their own (migration 0041). Everybody the
  credits name is one person, whatever the credits call them: a record
  with the ids TMDB, TheTVDB and IMDb file them under, the other names they
  go by and their name in their own script, which every credit is filed
  under as it is written. A credit the sources give again keeps the person
  it had, so a credit split off a homonym, given to somebody by hand, or
  merged with its person into another stays where it was put. At the
  upgrade, a record is made for each TMDB id the credits hold and for each
  name the others give; a credit by name alone is taken for the one person
  known by a TMDB id who goes by that name — and split off by hand where
  that is a homonym.
- A person's page reads their work by job — acting, directing, writing,
  producing, each with how many works — in the order of the years, the
  titles or the scores, films or series apart, a guest's episodes gathered
  under their series with how many and which years; their name in their
  own script is marked with its language. What TMDB says of them is asked
  the first time their page is read and kept a month. A person TMDB does
  not know has a page too, at `/people/{id}`, and the cast on a work's page
  leads to it; `/person/{tmdbId}` still leads where it did.
- The index of people, `/people`, from the Browse menu: by letter and by
  job, the most credited first or by name, and a name found as the search
  finds it (`GET /api/v1/people`).
- Administration › People: everybody, those known by no TMDB id and those
  who share a name — the likely homonyms and duplicates; two records merged
  into one, credits split off onto a record of their own, somebody entered
  or put right by hand with their ids, each on the audit trail
  (`person.created`, `person.updated`, `person.merged`, `person.split`,
  `person.credited`). The editor's People tab leads each credit to its
  person and gives a credit typed by name the person it is of.
  `POST /api/v1/people`, `PUT /api/v1/people/{id}`,
  `POST /api/v1/people/{id}/merge`, `…/split` and `…/credits`.
- Each episode's guests, director and writers, read from the season
  documents TMDB already answers: credited on that episode — the work's
  own, as TheTVDB may number it — and not on the series, whose cast is what
  it was.
- TheTVDB's characters, the first `tvdb.castLimit` of them (25 when
  unset): matched into the cast another source gave by name, whatever its
  accents, its case and the order of its words, giving the person
  TheTVDB's id; those the cast lacks are added after it, and the editor's
  sources credit TheTVDB beside the source of the cast.
- The NFO's `<actor>` names the person by `<tmdbid>` and `<imdbid>` where
  their record has them.
- This server's own pages are given copies of the pictures it keeps, at
  the widths they are drawn at — a poster at 240, 480 and 960 pixels, a
  background at 640, 1280 and 1920, a logo at 400 and 800, a still at 320
  and 640, a photograph of the cast at 120 and 240 — as WebP, never wider
  than the picture nor than 1920 pixels. A copy is named by its picture's
  hash and its width (`/media/<hash>-480.webp`), made the first time a page
  asks for it, and kept beside the picture; the one a page asks for first,
  a poster's 480 or a background's 1280, is made as the picture is stored.
  On the development catalogue, at 1440 pixels on a dense screen, the home
  page's pictures weigh half what they did and a work's 58 % less. Clients
  are given the originals, as before; `docs/media.md` says how the copies
  are made and kept.
- What a page draws while a picture loads: the colour most of it is and a
  ThumbHash sketch of it, worked out as the picture is stored and given by
  the native API with its size (`pictures`, beside a work's `images`). The
  interface paints them under the picture and gives its box its
  proportions before a byte of it arrives; a poster card's frame takes the
  poster's colour rather than its genre's.
- **Prepare the pictures** (`media.variants`), on Tasks and on the Media
  page, which says how many pictures kept before this version have neither
  a placeholder nor their first copy: it prepares them a few at a time, can
  be stopped, and takes up where it stopped. It runs only when somebody
  runs it.
- AVIF copies at night: with the new setting `media.avif` on (off until it
  is set), the task `media.avif` makes, each night at 03:00 UTC and on
  request, an AVIF copy of every poster at 480 and 960 pixels and of every
  background at 1280 and 1920, one at a time on one core, a third lighter
  than the WebP. A page offers them only where they exist. The container
  image is built with rav1e's assembly (the `avif-asm` feature), which
  makes a copy in less than half the time.
- Key art, disc art and character art: `keyart` (a textless poster of
  TMDB's or Fanart.tv's, or one put on by hand), `discart` (Fanart.tv's
  `moviedisc`) and `characterart` (Fanart.tv's, filed as clear art until
  now), shown in the editor's Artwork tab and offered when adding a
  picture, and exported as `keyart.jpg`, `discart.png` with `disc.png`
  beside it, and `characterart.png` — none of them ever a `<thumb>` of the
  `.nfo`. Fanart.tv's 4K backgrounds are read too, after its HD ones.
- Plex is given a `backgroundSquare`: the middle of a work's lead
  background, 1080 pixels a side, where this server keeps the background.
- A genre, a network or a studio, a year and a decade have pages of their
  own: `/genre/drama`, `/network/hbo`, `/year/1999`, `/decade/1990`. Each
  leads with its name — a genre's over a band in the colour its chips
  wear — how many works it holds, its programmer's note and the five rated
  highest, then lists every one of them in the catalogue's own list, its
  filters, orders and views, with the page's subject always applied. A
  work's genres, network and year lead there, as do the genres of the
  Browse menu, and a link to one carries a preview of it wherever a reader
  with no credential may see the catalogue. `GET /api/v1/genres/{slug}`, `/networks/{slug}`,
  `/years/{year}` and `/decades/{year}` answer them.
- The programmer's note: a few lines in the catalogue's own voice, set
  apart in brass, on the work the front page features, on each selection
  and on each genre's, network's, year's and decade's page — written for
  each language, the English one standing in for a language with none. A
  restricted Markdown (paragraphs, emphasis, links to pages of the site),
  checked as it is saved and never read as HTML. An editor writes it in
  place on the page, with what it will look like beneath the field, or
  from *Administration › Catalogue › Programmer's notes*; each change is
  `editorial.updated` in the audit trail; `/api/v1/editorial` reads and
  writes them, a thing nothing is written about answering `null`
  (migration 0043).
- Two works side by side, `/compare?a=…&b=…`, from a work's *Compare with
  another work*: their scores source by source, running times, seasons and
  episodes, networks or studios, genres, and the people both credit with
  what each did on each. `GET /api/v1/compare`.
- Traces of each request, sent over OTLP to Tempo, Jaeger or an
  OpenTelemetry collector when `OTEL_EXPORTER_OTLP_ENDPOINT` names one —
  off otherwise, and nothing built. A request is a server span named by its
  route, and each call it makes to a provider a client span under it, which
  carries the trace on in a W3C `traceparent`. A trace is named by the
  request's id, and a trusted proxy's `traceparent` is joined. Only the
  spans leave, every address in them masked; `OTEL_SERVICE_NAME`,
  `OTEL_TRACES_SAMPLER` and the rest of OpenTelemetry's variables apply.
  See `docs/monitoring/README.md`.
- Each JSON log line written in a request begins with its `trace_id`,
  which leads from a line in Loki to its trace in Tempo.
- Administration › Server log: the last two thousand lines the server
  wrote, by level and by words, followed as they come, a request's lines
  one press away, downloaded as text or JSON lines; every secret in them
  masked. `GET /api/v1/admin/logs` answers the same, for an administrator.
- Error reports to a Sentry or a GlitchTip, off until a DSN is set under
  Settings › Error reports (`sentry.dsn`, written once and never shown,
  `sentry.environment`, `sentry.sampleRate`), and taken at once on every
  instance: each error line, masked, with the `trace_id` and `request_id`
  that find it in the log and the traces.
- Figures: `ams_http_responses_total{surface,status}`, the database's pool
  (`ams_db_pool_size`, `_idle`, `_max`, and `ams_db_pool_wait_seconds`),
  `ams_queue_depth{kind}` for the refreshes due, the media to fetch and
  the webhook deliveries, `ams_refresh_failed`, and
  `ams_tls_expiry_seconds{certificate}`.
- `docs/monitoring/alerts.yml`: eleven alerts — down, no leader or two,
  server errors, a source failing, failed refreshes rising, Valkey
  unreachable, the pool exhausted, a certificate ending, a stale backup —
  checked by `promtool`, with tests; the Grafana dashboard gains the
  statuses, the pool, the queues, the certificates and the archives.
- A field of the work editor is edited where it is shown: its value opens a
  box in its place, and the change is kept, marked in brass on the field
  and its tab, until the bar along the foot of the page saves it — *Save
  and stay* (⌘S), or *Save and open the next* work of the catalogue's list
  (⇧⌘↵). Leaving with a change unsaved asks first.
- The editor can show the work's public page beside it, from 1280 pixels
  of screen, or over it below that; it reloads after each save.
- The administration's tables keep their head in view, are ordered by a
  column's head, hide and show their columns and set their density — kept
  with the account, in every browser — become cards on a narrow screen,
  and are walked a row at a time with the keyboard.
- The catalogue keeps its search, filters and order in the address; it
  offers a few views, and saves your own under a name, with your account.
- The palette does what the page is about: refresh a work or the rows
  chosen, lock its overview as it is, enable or disable it, add it to a
  selection, run a task. Each command shows its keys, which work without
  it; `g` then a letter goes to a place.
- The catalogue lists the works whose pictures or theme the media store
  gave up fetching (`?missing=mediaFailed`), and says beside each of its
  filters how many works it leaves (`GET /api/v1/admin/gaps`).
- What a person keeps of their own way of working is kept with their
  account: `GET`, `PUT` and `DELETE /api/v1/account/preferences`
  (migration 0045).
- The Jobs page follows the tasks as they run, whichever instance runs
  them: `GET /api/v1/admin/tasks/stream` sends, as server-sent events named
  `tasks`, the whole board at once and again whenever a run starts, moves
  on or ends — read from the history every instance writes and the holds
  they share — with a comment every fifteen seconds and a new stream every
  five minutes. A running task's card draws how far it has got, and offers
  *Cancel*, *Log* and, once it has run, *Run again*. Where the stream
  cannot be opened the page asks every few seconds instead, and a hidden
  tab is followed by neither.
- The sweep, the anime identifier list, IMDb's ratings and the archive can
  be kept to a window of the day (`01:00` to `06:00`) or run at the
  moments a cron expression names (`0 4 * * 0`), in UTC: set from their
  card, which says the next three runs in the reader's own time as the
  expression is written. `PUT` and `DELETE /api/v1/tasks/{id}/schedule`,
  `POST /api/v1/tasks/schedules/preview`; kept in `task_schedule`
  (migration 0044), so every instance obeys the one set on another. The
  task that keeps the catalogue's order current, `listing.relist`, is
  listed with the others.
- *Import many*, on the Import page: ids pasted, a CSV or JSON file dropped
  — Radarr's, Sonarr's, IMDb's and Trakt's exports read by their columns —
  or works picked from the search are set beside the catalogue (already
  here, to import, not found, not an id, film or series?, repeated), then
  imported as one run of the task `import.batch`: into the hand-made
  selections chosen, switched on or not, each series' episodes fetched at
  once in a language chosen. Two thousand lines a batch.
  `POST /api/v1/items/import/preview`, `POST /api/v1/items/import/batch`.
- Import rules, at the foot of Lists: TMDB's most popular films or series
  of the last week to year, or another server's list followed by its
  `ids.txt` or an Atom or RSS feed, brought on a schedule into a hand-made
  selection — in place of its works or beside them — each run a run of
  `import.rules`. `GET` and `POST /api/v1/import/rules`, `PUT` and
  `DELETE /api/v1/import/rules/{id}`, `POST /api/v1/import/rules/{id}/run`,
  `POST /api/v1/import/rules/preview`; kept in `import_rule` (migration
  0044).
- The media by work: the Media page ranks the works by what their media
  and copies weigh, by how many they keep or by how many were given up on
  (`GET /api/v1/media/works`), a work's media list gives its `totals`, and
  a dashboard tile says what is kept, what it weighs, names the three
  heaviest works and leads to the works whose pictures were given up on.
- IMDb's titles by region and its episodes, two more of its
  non-commercial lists, each off until switched on (`imdb.akas`,
  `imdb.episodes`) and each downloaded weekly by a task of its own —
  *IMDb titles by region*, *IMDb episodes* — that can be run by hand,
  given a window or a cron expression, and stopped. Neither list is ever
  held whole: half a gigabyte and fifty-five megabytes are read as they
  arrive, a line at a time, and only the works and series held here are
  kept (migration 0046), written a batch at a time. Radarr is given a
  film's titles in the regions of the new setting `imdb.regions` — per key
  and per address too; unset, the country of the language it is answered
  in — among its alternative titles, each once; Sonarr is given none,
  since each alias would cost it a search. The data stays out of the
  search, the feeds, the exports and the relays, as IMDb's terms ask.
- An episode's IMDb id, matched by its season and number in the official
  order where IMDb numbers it alike — never a special, nor a number IMDb
  gives twice, nor a season IMDb counts with fewer episodes than the
  catalogue but the last: `<uniqueid type="imdb">` in its `.nfo` document,
  and on its page IMDb's rating of it, marked *by number*, with a link to
  IMDb. `GET /api/v1/items/{id}/imdb/episodes` gives them; IMDb's daily
  ratings list keeps the episodes' ratings while the episodes are read.
- *Lists downloaded whole* on Administration › Sources: what IMDb's three
  lists and the anime identifier list bring, whether each is on, when it
  last landed and ran, and when it comes next
  (`GET /api/v1/sources/datasets`).
- A styleguide for whoever works on the interface: every component in each
  of its states — at rest, under the pointer, reached by the keyboard,
  pressed, disabled, waiting, failed and empty — in both themes and both
  languages, side by side, at `/__styleguide` in a development build or
  one made with `vite build --mode styleguide`. What ships never has it.
- The interface is held to pictures: CI compares every gallery of the
  styleguide, and a few pages as a visitor and an administrator first meet
  them, with pictures drawn in the official Playwright image; **Draw the
  pictures again**, a workflow run by hand, draws them anew and opens a
  pull request with the ones that changed.
- Five glyphs: *compare*, now beside a work's *Compare with another work*,
  *bookmark*, *keyboard*, *filter* and *history*.
- **The catalogue for agents.** An MCP server at `/mcp`, off until an
  administrator switches it on (`mcp.enabled`, on **Keys & network**):
  Claude Code, Open WebUI or any agent that speaks the Model Context
  Protocol can search the catalogue, read a work and its episodes, the
  week's schedule, the curated lists, where a value came from, the
  server's health and what needs a hand — eight tools that only read, each
  call written in the audit trail as `mcp.called`. It takes a key with the
  new `mcp` scope, in a header; given that scope alone, a key opens `/mcp`
  and nothing else. The panel makes one and gives the line that connects
  Claude Code. See *Connecting Claude Code or Open WebUI* in the API's
  documentation.
- **Pages by cursor.** The catalogue's list, the audit trail and a
  notification destination's log answer with `nextCursor`; given back as
  `cursor`, the next page begins just after the last row read, whatever
  was added or removed meanwhile. The offset keeps working.

### Changed

- MyAnimeList is reached through Tenrai before Jikan: the official API when
  `AMS_MAL_CLIENT_ID` is set, Tenrai otherwise, and Jikan — whose public
  service closed on 1 October 2026; `AMS_JIKAN_UPSTREAM` is for an instance
  of your own — only as the last way in while `mal.fallback` is on. The
  hints, the Sources page and the documentation say so.
- The public footer credits each source on its own terms: TheTVDB with a
  direct link, TVmaze with its licence named (CC BY-SA 4.0), MyAnimeList
  "via Tenrai" while the mirror serves — `GET /api/v1/sources` lists
  `tenrai` then — beside the notices TMDB and IMDb require.
- The interface ships its fonts as woff2 alone. Libre Bodoni's faces are
  declared by the interface rather than imported from the package, whose
  stylesheets listed a woff beside every woff2 — twelve files for browsers
  nobody runs it in.
- The lines a request writes to the log carry its method, address and id
  at the default level: the request span is at `info`, where it was
  `debug` and never entered.
- Internal, with nothing to see from outside: CI's PostgreSQL job runs every
  test that opens a database or builds the whole server — the native API's
  handlers, the Plex provider, the relays, the services, the clients'
  authority, the update check, the settings reference, the arr history —
  where it ran the repositories and the parity test alone, each server a
  test builds given a PostgreSQL database of its own; CI typechecks the
  end-to-end suite (`npm run typecheck:e2e`), which Playwright compiles
  without checking, and the fourteen strictness errors nobody saw are
  fixed; four functions and a constant kept under `#[allow(dead_code)]` are
  gone, and six fields TMDB's models read nowhere; the transfer's own test
  follows `DROP TABLE`, `CREATE TEMP TABLE` and the name a renamed table
  takes; the provider fan-out a refresh awaits is boxed, so a debug build's
  futures stay small; `CONTRIBUTING.md` says how a release is cut.
- The OpenAPI document gives the values of the fields the native API fills
  from a fixed set, where it said "string": a site's access, what an API
  asks of a caller, which relay and whose key it asks with, how MyAnimeList
  is reached, the media store's backend and what is kept of each of a work's
  media, the clients' door's certificate, a cache's space, a destination's
  kind and why a test of it was not sent, a run's status and its entries'
  outcome, a task's id, a push's outcome, a setting's source. Nothing the
  server sends or accepts has changed; a client generated from the document
  gets the values, and the interface's types take them from it instead of
  repeating them by hand.
- `transfer` reads its source as of one moment — one read transaction,
  `REPEATABLE READ` on PostgreSQL — and a table a chunk at a time rather
  than whole: a database a server is writing to copies without an episode
  whose season was read before it existed, and a large table no longer
  passes through memory in one piece.
- The command line is parsed by clap: `--help` lists every command, and an
  unknown command exits with 2. An archive is put together beside the
  archives, in `AMS_BACKUP_DIR`, rather than in the system's temporary
  directory; `compose.multi.yaml` mounts a volume at `/data` for it. The
  backup settings have a panel of their own on the Settings page.
- `media_episode_order` is gone (migration 0037): a transfer between
  databases, and a backup, carry `media_order`, `media_order_episode` and
  `media_numbering` in its place.
- `POST /api/v1/items/{id}/refresh` and `POST /api/v1/items/{id}/sync` are
  documented as answering `RefreshAnswer` and `SyncAnswer`: the work, or
  the sync's outcome, as before — or, with `dryRun`, what they would write
  over.
- The bar at the top is calmer: the palette's ⌘K is said in the search
  field beside its `/`, and the languages are one small menu; between a
  laptop's narrowest width and 1280 px the search is the button that opens
  it under the bar, which no longer runs past the edge of the screen.
- Signing in and signing up say what is missing or wrong under each field
  once it has been left, or when the form is sent, in the interface's
  language, and put the cursor in the first field to fix; the password
  fields are named for password managers (`current-password`,
  `new-password`).
- Alternative titles lead to a search of the catalogue, and the directors
  and writers named under a synopsis to everything the catalogue holds with
  them.
- Nothing that says something is smaller than twelve pixels: a field's
  name, a chip, a rating on a card were eleven, a vote count eight.
- Counts follow each language's grammar (`Intl.PluralRules`): French says
  « 0 œuvre », and a new language can give its own forms.
- Going back slides the page the other way it came, and the scroll position
  is put back once the page it belongs to is drawn; dialogs, sheets and
  menus rise in and fall away. None of it moves for a reader who asked for
  less motion.
- Lists open in the interface's colours where the browser lets a select be
  drawn, and in the system's elsewhere.
- Text no longer jumps when the typefaces arrive: the system fonts drawn
  meanwhile are reshaped to Libre Bodoni's and Public Sans's measurements.
- Headings break into even lines and paragraphs no longer end on a lone
  word, where the browser can; the page keeps room for its scrollbar, so a
  short page and a long one line up.
- A long grid of posters lays out only the rows near the screen, and a
  poster's frame is tinted by the work's genre while the picture loads. The
  front page's rows keep their place while their reading is out, and the
  catalogue's count of results its line before the count is known: each row
  arrived above those already drawn and pushed the page down, a shift the
  Core Web Vitals spec now holds the pages to.
- An empty screen says why — nothing yet, nothing under these filters, a
  failure — and a failure with no network says so.
- `GET /api/v1/items?term=` is in the order of how well each work answers
  the term unless `sort` is given (`sort=relevance` says it); a term of
  punctuation alone finds nothing where it found every work, and a term
  shorter than three letters is looked for at the start of a name. Sonarr's,
  Radarr's and Plex's searches list the work held here by that very name
  before a better known one that only starts with it, and before TMDB's
  answers.
- The catalogue lists its filters' chips at the head of the filters, with
  "Clear all"; shows six columns from 1440 pixels; and asks for the next
  page as the end of the list comes near, the button staying for whoever
  reaches it first.
- The first start after the upgrade writes the search index in the
  background, a few hundred works a pass: a catalogue of fifty thousand
  works is searchable whole after about four minutes, and finds what is
  already written meanwhile.
- The bundled SQLite is compiled without its memory statistics
  (`SQLITE_DEFAULT_MEMSTATUS=0`), whose global mutex was the ceiling under
  many searches at once; `docs/perf/README.md` has the measurements.
- The search finds a person by every name they go by — TMDB's other names,
  their name in their own script — once, under their record, and a credit a
  lock hides names nobody: somebody whose every credit is hidden is not
  found. `GET /api/v1/search`'s people carry their record's `id`, their
  portrait, what they did (`jobs`) and the name they were `matched` by, and
  the palette leads to their page whether TMDB knows them or not; the
  list's `person` filter takes a record's id too, and leaves out what a
  lock hides.
- `GET /api/v1/people/{id}` takes a record's id as well as a TMDB id;
  `tmdbId` is absent for somebody TMDB does not know, and each of `roles`
  carries its credit's id and, for an episode's credit, the season, the
  episode, its title and the day it aired. Whoever may edit the catalogue
  is also given `record`, the record as it is kept.
- The first start after the upgrade writes the people's rows of the search
  index, and the index of people's counts, again in the background, as the
  works are written.
- No JPEG thumbnail (`-t.jpg`) is made any more: the pages ask for the WebP
  copies. Those already made are still served.
- A picture is decoded with limits: past 16,384 pixels a side, 100 million
  pixels or 256 MB of pixels it is not decoded at all, and is served whole.
- `media_asset` keeps each picture's colour and sketch, and `media_variant`
  lists the copies (migration 0042); a database transfer carries it. A
  backup carries no copy, which is made again when asked for.
- The Media page counts the copies and what they weigh, and
  `GET /api/v1/media/status` says so (`variants`, `unprepared`, `avif`,
  `preparing`).
- A genre is one genre whatever language its works were fetched in:
  TMDB's "Drama" and "Drame", its "Science Fiction" and AniList's "Sci-Fi",
  TheTVDB's "Children" and TMDB's "Kids" are listed under one slug,
  offered once and counted once, and a filter by any of their names finds
  them all. `genre=` takes any name a genre goes by, or its slug, and each
  genre of the facets carries its `slug`. Every work is listed again once
  in the background after the upgrade; the genres a work is served with to
  Sonarr, Radarr, Plex and the NFO files do not change. The similar works
  count a genre shared whatever language each names it in.
- A work's page shows a series' combined genre as the two it stands for —
  "Action & Adventure" is Action and Adventure — each leading to its page,
  as the catalogue already filed them.
- A panic is written as an error line, under the request it happened in,
  before the usual message on standard error.
- The sweep's cadence is read from its runs in the database, so it holds
  when another instance becomes the leader or the server restarts; the
  archive's schedule is looked at every minute.
- The Jobs page's history and the Media page's tables are drawn as the
  administration's other tables: the head stays in view, columns hide, a
  narrow screen gets cards, and the rows are walked with the keyboard —
  Enter opens what a run did, or a work's editor.
- The IMDb ratings' line under the further sources counts the ratings
  kept, episodes included, rather than calling them works.
- The colours that say a state are named for it — done, wants a look,
  failed — and the interface asks for them by that name wherever it says
  one. The lint refuses a bracketed size, corner or colour where the theme
  has a step for it, and writes the step in.
- The log no longer writes the MCP SDK's own lines below a warning
  (`rmcp=warn` in the default filter); `AMS_LOG` decides as before.
- `/.well-known/oauth-protected-resource`,
  `/.well-known/oauth-authorization-server` and
  `/.well-known/openid-configuration` answer `404` rather than the
  interface's page.
- `ams_http_requests_total` and its kin count `/mcp` under
  `surface="mcp"`.

### Removed

- The title index of 0022 (SQLite's `media_search` and its triggers,
  PostgreSQL's five trigram indexes on the works' titles), which the search
  no longer reads.

- `episodes` in `GET /api/v1/calendar`, deprecated since 0.8.0: the
  episodes are the entries of `entries` whose `kind` is `episode`, beside
  the films' releases.

### Fixed

- Every control is named with the words it shows (WCAG 2.5.3, Label in
  Name), as axe-core 4.14 now checks: a work's card is named by its poster,
  rating, title and year rather than "Open …"; the language button says its
  code without brackets; a day of the schedule's week is named by its short
  weekday and date before the month and what is on; the season chart writes
  a week's month as its axis does, and draws the count its name already
  says; in the administration, a row of the catalogue is named with its
  year, a field of the editor by what pressing it does and then by the value
  it shows, an order's copy by the words on its button, and a log line's
  trace by the id as far as it shows it.
- Sonarr is never told that a series does not exist when a source could not
  be asked. A series the catalogue holds is answered from it, as before; an
  id nobody holds is a `404` only when every source that could resolve it —
  TheTVDB, Skyhook, TMDB — answered that there is no such series, and a
  `502` when one of them timed out, failed or refused the connection: Sonarr
  takes a series for deleted on a `404` and keeps what it has on anything
  else. A search nothing answered while a source did not is a `502` rather
  than an empty list, which Sonarr reads as "no results"; a name the
  catalogue holds is still answered. On both editions of the surface.
- An `imdb:` lookup for a series is fetched once when asked for twice at
  once, as a lookup by the other ids already was.
- The page says which language it is read in from its first paint: the
  stored choice sets `<html lang>` before the interface loads, where it was
  `en` until it had.
- The editor's rail of seasons scrolls within itself on a wide screen: stuck
  beside the fields, a rail of forty seasons kept its last ones under the
  fold, reachable only at the page's end.
- French said "1 en échec" for none and "0 jours", "0 images"; counts of
  nought are now singular. The light theme's washes were the dark theme's
  colours.
- A shared address no longer carries the section the reader was at: pressing
  *Watch* or a section chip left `#watch` or `#details` in it, and the
  recipient landed mid-page.
- The catalogue keeps its titles readable beside the sidebar between 1024
  and 1280 pixels, where they were cut to a few letters: the identifiers
  and the time of the last change show from 1280 pixels, and the title
  column always keeps a width of its own.
- Every dialog is named by its title, which a screen reader says as it
  opens: they were announced as a dialog and nothing more.
- Lists to choose from show their chevron, in each theme's colour, on the
  field's own ink, with their words centred: the chevron had never been
  drawn, and the field had lost its fill.
- A disabled field looks disabled, and a field the page says is wrong
  wears the error's edge everywhere, not only on the sign-in forms.
- A plate's shadow carries the accent as it is, not as it was before it
  was lifted.

### Security

- The content security policy allows no inline styles: `style-src 'self'`,
  where it was `'self' 'unsafe-inline'`. The interface's styles are its
  stylesheet, and what React writes through a `style` prop goes through the
  CSSOM, which the policy does not judge; nothing was ever inline. The API's
  documentation alone, `/api/docs`, keeps the allowance for the styles
  Swagger UI writes as it draws — chosen by path, scripts this origin's
  there as everywhere.
- A scrape no longer needs an administrator's key: see the `metrics` scope
  above.
- The server's pages may be framed by the server itself, and still by
  nobody else (`frame-ancestors 'self'`, `X-Frame-Options: SAMEORIGIN`),
  for the editor's preview.
- The MCP SDK is pinned to `rmcp` 3.7, past GHSA-4432-vg92-fqh6 (an
  unauthenticated memory exhaustion in 3.0–3.5) and the earlier
  DNS-rebinding and session-leak advisories; `/mcp` answers only under the
  server's own names, refuses other sites' pages, takes no cookie, and is
  rate limited like the API.
- Where the backups' directory cannot be written, a backup is put together
  in the system's temporary directory under a name nobody can guess, in a
  directory only the server's user may read, made afresh each time —
  never under a fixed name another user of the machine could have made
  first, nor swept there beyond the server's own leftovers: a link planted
  under the old name would have led the sweep into a directory of the
  server's.
- `rustls-webpki` 0.103.16, `webpki-roots` and `webpki-root-certs` 1.0.11,
  `ctutils` 0.4.5 and `tokio` 1.54.1, past their advisories
  (RUSTSEC-2026-0381, -0382, -0383, -0385, -0386); the interface's `zod`
  and the documentation site's `vite`, `zod` and `undici` likewise. The advisory on
  `crypto-bigint` 0.5 (RUSTSEC-2026-0387) is set aside with its reason:
  `p256` only verifies public signatures and age encrypts with a
  passphrase here, and the fix waits for `openidconnect` and `age`.
- The workflows keep no token in a checkout, give the image's write right
  to the jobs that push it rather than to the whole workflow, pin the
  databases their tests start by digest, and run one at a time where two
  would collide. Rust is installed by rustup through an action of the
  repository's own, `.github/actions/rust-toolchain`: the commits of
  `dtolnay/rust-toolchain` they were pinned to had been left on no branch
  of it as its branches were rewritten, where nothing told them from a
  fork's. The minimum version's job reads the version from Cargo.toml.
- What lets anybody post as the server — a Gotify application's token, an
  ntfy topic's token, the address of a Discord or Slack webhook, which holds
  its own — goes over plain `http` only to an address of the home network
  (a private or Tailscale address, a name without a dot, `.lan`, `.local`,
  `.home.arpa`, `.internal`). Anywhere else it needs `https`: the
  destination is refused when it is saved, and a post says `cleartext`
  instead of sending it.
- A batch from Discover goes into twenty selections at the most; one that
  names more is refused before any is looked up.

## [0.8.3] — 2026-10-18

### Added

- A documentation site, https://dim145.github.io/arr-metadata-server/, built
  with Starlight from `docs/` and the README and published on GitHub Pages by
  `.github/workflows/docs.yml`. Each page is written once and stays readable
  on GitHub: the build rewrites the links between pages and stops on one that
  leads nowhere.
- `docs/settings.md`: every setting — what it holds, its default, where it
  may be set, the variable that seeds it — written from the settings registry
  by `UPDATE_DOCS=1 cargo test settings_reference`; `cargo test` fails when
  the page and the code disagree. `docs/reverse-proxy.md`: nginx, Traefik and
  Caddy in front of the server — `AMS_PUBLIC_URL`, `AMS_TRUSTED_PROXIES`, the
  headers read, the paths to keep off the internet.

### Changed

- The OpenAPI document (`/api/openapi.json`) describes what the server sends.
  Ten schema names stood for two types or more — `Role`, `Status`, `Counts`,
  `Mode`, `Entry`, `Kind`, `Source`, and Radarr's `RatingResource`,
  `ImageResource` and `AlternativeTitleResource`, which carried Skyhook's
  shape — so twenty-five fields were documented with another type's shape:
  each type has its own name now (`AccountRole` and `PersonRole`,
  `AccountStatus`, `SkyhookRatingResource`…). Every operation has an id of its
  own, `<module>_<handler>` (`users_list`), where fifty-three shared sixteen;
  and the sixty-seven fields the native API always sends, `null` when empty,
  are listed as required. Nothing the server sends has changed; a client
  generated from the document gets the new names. `cargo test` fails when two
  types share a name, when an operation lacks its id or shares one, or when a
  field always sent is documented as optional; the interface's generated
  types are a `.ts` the compiler checks.
- The README is down to what the server is, what it serves, a quick start
  and the first steps for Sonarr, Radarr and Plex. The rest moved, unchanged
  in substance, to new pages under `docs/`: installing, configuration (every
  environment variable), sources, languages, media, caching, several
  instances, accounts and access, security, the API.
- The interface loads only the language it is read in: English and French
  are separate files, the reader's fetched before the first paint and the
  other only when chosen. The first download is a third lighter: 489 kB
  instead of 746 (148 kB compressed instead of 235).
- An API's access policy reads the same, in the same colour, on the
  dashboard, the configuration page and the access page; the public bar's
  language switch takes the administration's segmented look.
- Internal, with nothing to see from outside: the interface's types are
  generated from the server's own OpenAPI document (`frontend/openapi.json`,
  kept current by `cargo test`, `UPDATE_OPENAPI=1` rewriting it, and turned
  into types by `npm run types`), and CI lints the interface (ESLint with
  typescript-eslint, react-hooks and jsx-a11y), runs its unit tests (Vitest)
  and fails when the generated types fall behind. The works' repository, one
  file of some five thousand lines, is six, each with its tests; the native
  API's handlers guard with `Identity::require_admin` and a new
  `Identity::require_write` instead of ten private copies of either.

### Fixed

- A film's releases in a country listed those with no date first, and an
  undated rating could stand for the country instead of the dated cinema
  release's.
- A field locked to an object shows its JSON in the editor, not
  `[object Object]`.

## [0.8.2] — 2026-10-18

### Added

- **Failed refreshes, grouped.** A notification destination can be told of
  failed refreshes together: they wait five minutes from the first, then go
  as one `refresh.failed` message — how many, counted by cause (the source
  and the kind of failure: `TheTVDB — timed out: 31`), the first works
  named — rather than one message per work; an outage of a source is one
  message. On by default for Discord, Slack, ntfy, Gotify and Apprise, and
  for the destinations of those kinds already made; off for `standard` and
  `json`, read by programs that want an event per work. Switched on the
  destination's form, `grouped` in the API; the message's JSON carries a
  `count`.

### Changed

- A supplement that does not answer — TVmaze, Fanart.tv, AniList,
  MyAnimeList, the Fankai wiki — no longer makes a work's refresh a failed
  one. What it gave before is kept, as it was, and the log says it did not
  answer; but the work is refreshed: no refresh error, not counted among the
  works whose refresh failed, and no `refresh.failed`. A hiccup of TVmaze
  flagged and told of every series refreshed meanwhile.

### Fixed

- TVmaze is given a minute in a background task — a refresh, a seed — and
  asked once more, after a pause, for what it never answered. Its servers
  take fifteen to twenty seconds, now and then, over what their cache does
  not hold, whatever the pace of the calls, and a refresh logged
  `TVmaze lookup failed … timed out` past the twenty it was given. A client
  waiting on this server still gives it twenty seconds, and no second try.
  TVmaze's API keys are not asked for: they open its user API, a premium
  member's own data, and change nothing of the public one's limit, which is
  per address.

## [0.8.1] — 2026-10-17

### Added

- **Plex is given a key in its address.** With `AMS_PLEX_AUTH=apikey`, the
  provider answers `/plex/<key>` and the paths under it, which is how Plex —
  sending no credential and keeping no query string — calls a provider: a
  Plex on another network, or behind an address that changes, is let in by
  the key rather than by a list of allowed addresses. The **Plex** panel of
  **Keys & network** makes a key for Plex, read only, and shows the address
  that carries it, once; revoking the key shuts Plex out. The key is checked
  as any other and carries its settings, language and country among them.
  Logs write the path as `/plex/***/…`. Asked by address, the provider
  refuses an address with a key in it (`403`, `plex_key_unused`) rather than
  answer as though the key mattered; `/plex` itself is unchanged. A Plex
  that already has the provider is given the new address through its API
  and uses it once restarted. `scripts/e2e-stack.sh` checks all of it
  against a real Plex Media Server (`plexkey`).

### Changed

- The web UI is type-checked by TypeScript 7, the native compiler, with the
  same diagnostics as 5.9. Dependabot no longer offers a new major of Node
  or of `@types/node`: the UI is built on Node's LTS line, moved by hand
  with ci.yml's `node-version`.

## [0.8.0] — 2026-10-17

### Added

- **Sonarr v5 is served.** It reads the second edition of the Skyhook API —
  `/v2/tvdb/shows/{language}/{id}/{seasonType}` and `/v2/tvdb/search` —
  answered from the catalogue beside the first, which Sonarr v4 keeps
  reading: the same series, with what v5 reads besides. Every language the
  series is named in (`translations`, its own among them, where Sonarr takes
  the original title from); the orders its episodes come in (`seasonTypes`:
  the aired order, then the DVD, absolute, alternate and regional orders
  TheTVDB keeps for it); a season's title and year — a title that only says
  the season's number is kept back, as the real service keeps it; and an
  episode's ids under both names the service and the client use. Asked in an
  order the series has, the episodes are numbered by it; in one it has not,
  as they aired, as Skyhook answers. The language is three letters, as Sonarr
  writes it: the series is answered in it when held so, else in the caller's
  `tmdb.language`, then in English, then as stored; a code that names no
  language is read as `eng`. Nothing changes in how `skyhook.sonarr.tv` is
  resolved. `scripts/e2e-skyhook-v2.sh` sets the real service's second
  edition beside this server's for a few real series and tells every
  difference apart as an addition or a failure.
- The schedule lists the films coming out beside the episodes, on each day
  one comes out — in cinemas, digitally, on disc; the kinds that fall on one
  day as one release — in the week with its poster and a chip a kind, in the
  month's cells after the day's episodes, on the front page's strip, and
  counted apart: "15 episodes · 2 releases". `GET /api/v1/calendar` answers
  both in `entries`, earliest first, each with its `kind`; `episodes` stays
  as it was. `calendar.ics` carries each release as an all-day event named
  in the language asked — *Interstellar — sortie en salles* — and
  `airing.atom` an entry for it.
- Radarr is sent each film's collection and the films recommended with it,
  as `api.radarr.video` sends them — `Collection` by id and name,
  `Recommendations` by id and title, twenty at most — on `/v1/movie/{id}`,
  `/imdb/{id}` and `/bulk`: read from what is held, never fetched for.
  Radarr's collections fill, and its Discover page has something to offer.
- MyAnimeList through [Tenrai](https://api.tenrai.org/documentation), a
  mirror written to Jikan's schema, when Jikan does not answer, and through
  Jikan when the official API does not: a way in that fails is passed over
  for five minutes, a 404 asks no other (`mal.fallback`, on;
  `AMS_TENRAI_UPSTREAM`). The Sources page says which way in serves.
- The webhook is told of three facts nobody did — `refresh.failed`, once
  when a work starts failing; `media.failed`, a picture or theme whose every
  try failed; `update.available` — its events are ticked rather than typed,
  and each destination can be tested from the Notifications page, which
  posts it `webhook.test`.
- A check for a newer version, off until turned on (`updates.check`): one
  anonymous GET to GitHub a day, said on the dashboard, by the version in the
  administration's bar, in the scrape (`ams_update_available`) and to the
  webhook once per version.
- A running series says on its plate what airs next — the episode, its day,
  how far off — and how far its season has got, in the season chart's words.
  The rows that scroll sideways — a work's seasons, a person's portraits, and
  on a phone the related, similar and front-page rows — fade at the edge
  where they go on, with two arrows to walk them.
- The published image says what it is and where it came from: an SBOM and
  the build's provenance beside each platform's image in the registry, a
  keyless signature by digest, GitHub's attestation of the build, and the
  binary lists its own dependencies for scanners and `cargo audit bin`. A
  security policy, a contributing guide, a code of conduct, issue forms and a
  pull request template; Dependabot proposes updates weekly, grouped.
- Plex can take its metadata from this server. Plex Media Server 1.43 and
  later accept a custom metadata provider, and this server is one, at
  `/plex` on the interface's door: add `{your address}/plex` in Plex under
  Settings, Metadata Agents, make an agent of it, and choose it in a
  library's advanced settings. Films and series are served, seasons and
  episodes included: what is locked here is what Plex shows, in the language
  Plex names (`X-Plex-Language`, else the caller's `tmdb.language`, else
  English), with the rating and release day of `X-Plex-Country`.
- A file Plex scans is matched by an id Plex gives — this provider's own, or
  an IMDb, TMDB or TheTVDB id, the old agents' `com.plexapp.agents.*` among
  them — then by title and year, among the works the catalogue holds and
  then through the search Sonarr's and Radarr's lookups use. A match by title
  fetches nothing, and one by id follows a few of the ids given, each once —
  for a caller who may not see works for adults, among the works the
  catalogue holds alone; the work Plex then asks for is fetched and kept. A
  series
  offers the orders the catalogue keeps for it (`SeasonType`) and is laid
  out in the one Plex asks for (`episodeOrder`); the pictures kept here are
  given under `AMS_PUBLIC_URL`, or the host Plex called.
- A Plex panel on the Keys & network page gives the address to paste, with a
  copy button, the switch that answers Plex (`api.plex`, on by default) and
  a reminder that Plex sends no credential: its server's address must be on
  the list of allowed addresses just below. `AMS_PLEX_AUTH` sets what the
  provider asks for, as `AMS_ARR_AUTH` does for Sonarr's and Radarr's routes
  (`allowlist` by default); the Opening & APIs page lists the provider, and
  `ams_http_requests_total` counts it under `surface="plex"`.
- `GET /api/v1/export/kometa.yml?kind=movie` (or `series`) writes what is
  locked here as a Kometa metadata file, to correct a Plex library: an entry
  for each work with a lock, matched by TMDB id for a film and TheTVDB id
  for a series, else by IMDb id, else by title and year, carrying only what
  was locked — titles, summary, tagline, first release, rating, studio,
  genres, the chosen poster and background, a series' seasons and episodes.
  `language=` asks for another language's locked texts. It needs an editor's
  or an administrator's key — one limited to reading will do; the settings
  page offers it as a download.
- A selection is served as a text file of identifiers for Kometa's "Text
  File" builder — `/api/v1/lists/{key}/ids.txt`, a work a line, `tmdb:949`
  for a film, `tvdb:348303` for a series, the title after a `#`, and
  `?kind=movie` or `?kind=series` for the works one Kometa library holds —
  and as an Atom feed (`feed.atom`), the latest added first, each work dated
  by the day it joined. Both are read as the selection's page is, a private
  selection being an editor's or an administrator's — through a key of
  theirs that only reads, too — and their addresses are on the selection's
  page and in its editor beside Sonarr's and Radarr's.
- A selection has a cover, chosen in the administration among the
  backgrounds of its works or by any picture's address, with the dialog
  every other picture is chosen with. It is shown above the selection on the
  selections' page, at the head of its own page, and as its preview where it
  is shared (`cover` on `PUT /api/v1/lists/{key}`: empty, it takes it away;
  left out, it stays).
- The `.nfo` export can be asked for one selection's works alone
  (`POST /api/v1/export/nfo?list=<slug or id>`, with a button in the
  selection's editor). A film that belongs to a TMDB collection carries
  `<set>`, as Kodi reads it, so that a library groups its films; a season
  with a title of its own is a `<namedseason>` in the series' document, and
  its poster a `<thumb>` of that season.
- Your own Sonarr and Radarr can be connected the other way, on a new Sonarr
  & Radarr page (`/admin/arr`, administrators): the address each answers at
  and its API key, which is written once, never shown again and kept out of
  the log. A test asks each who it is (`/api/v3/system/status`) and says its
  version, or why it did not answer. A private network and this very machine
  are reached; link-local and cloud-metadata addresses are refused, and a
  redirect to another origin is never followed, so the key goes nowhere else.
- With `arr.pushRefresh` on (off by default), a correction made here reaches
  Sonarr and Radarr at once: a lock put on a work, a season or an episode,
  changed or taken off, an edit of its seasons or episodes, a sync, or a
  refresh that changed what the work is served as asks Sonarr (for a series)
  or Radarr (for a film) to read it again, rather than at its own refresh
  twelve hours on. A burst of changes is one command, ten seconds after the
  last of them; a refresh that found everything as it was tells nobody. What
  was sent lately, and how it went, is listed on the page.
- A new task, *Seed from Sonarr and Radarr* (`arr.seed`, by hand on the
  Jobs page or on the new page), reads every series Sonarr holds and every
  film Radarr holds and imports what is missing the way the import page
  does, one work after another, gently. A work held already is passed over,
  so it can run again at any time and fetch only what came since, and it can
  be stopped; each work is written down in the run as imported, already held
  or not found.
- Renumbered episodes are told. When a refresh or a sync finds that TheTVDB
  moved episodes of a series — a season cut in two, absolute numbers
  shifted — the audit trail says so (`item.renumbered`), with how many moved
  and the first of them (`S01E05 → S02E01`), and a notification destination
  can be told of it. A numbering kept because TheTVDB did not answer moves
  nothing, and an episode added or gone is no move.
- The TMDB and TheTVDB relays can hand each client's own key on instead of
  the server's: *Whose key the relays ask with*, on Opening & APIs
  (`tmdb.relayCredential`, `tvdb.relayCredential`: `server`, the default, as
  the relays always did, or `client`). With `client` the server's key is
  never used; a key issued here is refused with a `401` before the service
  is asked; nothing asked with a client's key is kept for another; and where
  `AMS_TMDB_AUTH` or `AMS_TVDB_AUTH` asks for a key, the listed addresses
  guard the relay instead. The locks apply either way.
- The TMDB relay writes the locks into more of TMDB's documents: a season
  (`/3/tv/{id}/season/{n}`) — its name, overview, date and poster, and its
  episodes' titles, overviews, dates, runtimes and stills — one episode, and
  the results of `/3/search`, `/3/trending` and `/3/discover` — each
  result's title, overview, date and pictures, for every work of the page
  the catalogue holds with a lock. A regular episode is paired by its
  numbers, a special by the TMDB id the catalogue gave it, and neither when
  the catalogue knows it under another TMDB id.
- The TheTVDB relay writes the locks into more of its documents: the
  translations a record carries when they are asked for
  (`meta=translations`), with an entry added for the catalogue's language
  and for each language a text was locked in alone where TheTVDB has none,
  as Jellyfin's plugin reads them; a season's record (`/v4/seasons/{id}`,
  `/extended`) and the seasons a series lists; the episodes a record carries
  (`meta=episodes`); and a page of a series' episodes in any of its orders,
  which is what Seerr's TheTVDB option reads.
- Webhooks and other notifications get a page of their own, Notifications
  (`/admin/notifications`): any number of destinations, each with the events
  ticked for it, a test and a log. A destination is a Standard Webhooks
  receiver, Discord, Slack, ntfy, Gotify, Apprise or JSON, as before. Each
  is told what is ticked for it — the audit trail's actions and the three
  facts nobody does (`refresh.failed`, `media.failed`, `update.available`) —
  or every event with `*`; changes to destinations are in the audit trail
  too (`notification.created`, `.updated`, `.deleted`).
- A Standard Webhooks destination is posted `{type, timestamp, data}` with
  the `webhook-id`, `webhook-timestamp` and `webhook-signature` headers the
  specification defines: `v1,` and the base64 HMAC-SHA256 of
  `{id}.{timestamp}.{body}` under a `whsec_` secret the server makes, shown
  once when the destination is saved and made anew on request. The
  `webhook-id` is the event's, the same for every try and every replay, so a
  receiver can drop one it has already handled.
- An event is written down for each destination that wants it before
  anything is sent, and a worker of its own sends it: a slow or failing
  destination costs the action nothing, and a restart loses nothing owed.
  What is not taken is tried again after 5 seconds, 5 minutes, 30 minutes, 2
  hours, then 5, 10 and 10 hours — longer when the address asks so with
  `Retry-After` — and given up on after the eighth try; `410 Gone` switches
  the destination off, and the page says why. A destination with a thousand
  deliveries waiting is owed no more until it catches up.
- Each destination has a log: every delivery with its event, what came of
  it — the status answered, or why the address could not be reached, and how
  long it took — its tries and its next one. A delivered or given-up one can
  be replayed, under the same `webhook-id`. The log is kept thirty days, the
  newest thousand of each destination.
- A title or an overview — of a work, a season or an episode — and a work's
  tagline can be locked for the readers of one language alone. A work served in a
  language is given what was locked in that language, else what was locked
  in every language, else the translation, else the text it is stored in: by
  the native API, Sonarr, Radarr and the `.nfo`, and by the relays as
  *Changed* below says.
  `PUT /api/v1/items/{id}/overrides` takes `language` (`fr`, `fr-FR` and
  `fra` are one); in the editor, a field shown in a language through *Show
  in* asks whether an edit is for this language alone or for every one.
- A credit, a picture or an alternative title a source gave can be hidden
  rather than removed, and a credit's character and place corrected. Each is
  a lock naming what it holds by what it is — a credit by the person's TMDB
  id (or name) and role, a picture by its address, a title by its text and
  language — so it holds through every refresh, and a hidden one is in no
  answer: Sonarr, Radarr, the `.nfo`, the site, the lists of people,
  pictures and other titles the TMDB and TheTVDB relays hand on. The People
  & titles and
  Artwork tabs hide, show and correct each row in place; a locks document
  holding such a lock is version 2, and version 1 still imports.
- The administration's catalogue says what each record lacks. Every row
  leads with its poster and carries four marks — a poster, an overview, an
  IMDb id, a first refresh — said in words to the pointer and a screen
  reader, struck through where missing. Four filters — *No poster*, *No
  overview*, *No IMDb id*, *Never refreshed* — narrow the list together and
  are kept in the address (`/admin/catalogue?missing=poster`);
  `GET /api/v1/items?missing=poster,overview` lists the works lacking both,
  for those who may edit the catalogue.
- A row's actions — refresh, enable or disable, delete, the public page, the
  editor — are behind one button, which fits a phone, where they used to be
  in the editor only.
- Rows ticked in the administration's catalogue can be given one field at
  once with *Change a field…*: the original language, the status, the
  network, the studio, the adult flag or the content rating set to one
  value, a genre added or taken off, or the lock on any of them lifted. Each
  work is its own request and its own line in the audit trail; a sentence
  says first what is about to happen, and the run ends with how many were
  done, left as they were, passed over or refused, and why.
- *Ask the sources again…*, on the same rows, asks some of the sources
  switched on about each work they describe, as the editor's sync does for
  one: the other sources keep their last answer, and a work entered by hand
  or never refreshed in full is passed over.
- The editor's seasons tab shifts every dated episode of a season by a
  number of days — a season pushed back a week — with the episodes, their
  dates now and after, laid out before anything is done. The day each aired
  and its broadcast instant move together, and each is locked at its new
  value.
- An entry by hand takes every field the server does. The form asks for the
  status, the runtime, the first aired or in-cinemas day, the network, the
  studio, the genres and the IMDb id beside the title, year, overview and
  the TMDB and TheTVDB ids, and says what is wrong beside each field before
  anything is sent. The server checks the same: a status the kind does not
  have, a year not between 1800 and 2200, a runtime past 10,000 minutes, an
  identifier of nought or an IMDb id not shaped `tt` and seven to ten digits
  is refused with a `400`.
- The order of the sources is a setting, `sources.priority`, put in order on
  the Sources page: a source moves a rank with its arrows, or is dragged
  onto another's place, and the matrix's columns follow. Every refresh
  merges the sources in that order, so a work takes a new order at its next
  one; *Back to the starting order* restores the one the server started
  with, and `GET /api/v1/sources/rules` gives it as `defaultOrder`.
- How long a work keeps before it is refreshed is a setting:
  `refresh.ttlContinuing` for a running series or a film not out yet,
  `refresh.ttlEnded` for an ended series or a released film, in seconds, on
  the Settings page beside the other refresh settings. The scheduler reads
  them each time it schedules a work.
- Release dates and ratings are kept country by country. Every country TMDB
  lists for a film is kept — each premiere, run in cinemas, digital and
  physical release, with its day, its rating and TMDB's note (a festival, a
  service) — and every rating TMDB and TheTVDB give a series, where only one
  of each was kept (`releases` on a work in the native API). Radarr is sent
  every country's certification, as api.radarr.video sends them, and takes
  the one of the country it is set to. Filled in as each work is next
  refreshed.
- A work's page dates and rates it for its reader. The plate shows the
  rating of the reader's country, and a new panel, *Releases* for a film and
  *Certifications* for a series, lists that country's days and rating, every
  other country a press away. The reader's country is the one picked under
  *Where to watch*, else `tmdb.watchRegion` as set for them, else the
  language's own; where it has none, the record's own rating is shown with
  the country it is of.
- The schedule places a film on its reader's day. In `/calendar`, the week,
  the month, `calendar.ics` and the airing feed, a film comes out on the day
  it comes out in the reader's country — in cinemas, digitally, on disc —
  where that is known, and on its own dates otherwise; a date fixed by hand
  stays where it was put. `GET /api/v1/calendar` takes `region` to ask for
  another country.
- The tagline, the countries and the companies are kept. TMDB's tagline is
  shown under the title; every country a work was made in and every company
  that made it are kept, where only the first of each was. They are on the
  work's page and in its NFO (`<tagline>`, a `<country>` each, a `<studio>`
  each), and all four can be locked in the editor.
- A work keeps TMDB's writers (the screenplay, the story, the novel), a
  series' creators and a film's producers beside its directors, each with
  the job TMDB gives them; Radarr is sent those jobs, and the page names
  each job once with its people. How many of TMDB's actors a work keeps is a
  setting, `tmdb.castLimit`: 25 as before, up to 200.
- TMDB's Wikidata item is kept as an identifier, linked from the page and
  editable among the others. The format AniList gives an entry — OVA, ONA,
  TV shorts, special, music video — is shown on the page as a chip where it
  says more than *series* or *film*.
- The site has a bar along the foot of a phone's screen — Home, Browse,
  Schedule, Seasons and More — where a thumb rests, in place of a menu
  button at the top that took two gestures to change section. The place the
  reader is in is marked by a rule as well as a colour, and *More* opens a
  sheet with what the four leave out: the collections, the selections while
  there is one, the figures, the lamp, the language, and the account or the
  way in. The page keeps room under its own end for the bar, the footer
  included.
- The browse page lists as well as it grids. A switch beside the order lays
  the results out as rows — a small poster, the title, the year and the
  kind, the score, the status, three genres at most, two lines of synopsis —
  each with the one link, which is the whole row. `?view=list` is a link to
  it; what the reader chose last is remembered in the browser for an address
  that says nothing, and clearing the filters keeps the view. A long list is
  not laid out until it is scrolled to.
- The settings page can be searched. A setting is found by its title, its
  key or a word of what explains it, accents and ligatures folded (*oeuvres*
  finds *œuvres*), and the index of the page follows what is left. A setting
  changed from what it began as is marked *Modified*, says what that was,
  and goes back to it in one press; *Changed only* lists those. What the
  server was started with — its version, its database, its public address,
  the policy at each door — is a section of its own at the foot of the page.
  `GET /api/v1/settings/server/-` carries each setting's `default`.
- The dashboard opens on what there is to do (`GET /api/v1/admin/todo`):
  works whose last refresh failed, with no poster, no synopsis, no IMDb
  identifier, or never refreshed; API keys that lapse within fourteen days;
  pictures and themes given up on. Each line leads into the catalogue
  filtered to those works (`/admin/catalogue?missing=poster`) or into the
  page that settles it, and a figure of nought is no line. Each counts the
  works the list it leads to shows, those switched off among them, and adult
  titles as the server's policy has them.
- `scripts/e2e-stack.sh` runs the whole stack end to end with the real
  software, from the tree's own binary on a catalogue of its own:
  Sonarr 4, Sonarr 5 (a pre-release, 5.0.0.2635), Radarr and a Plex Media
  Server in Docker (`compose.e2e-stack.yaml`), each resolving
  `skyhook.sonarr.tv`, `services.sonarr.tv` and `api.radarr.video` to the
  server and trusting its authority. It searches and adds real series and
  films, compares seasons, episodes, classifications and collections with
  what the server serves, adds a series in French and in its DVD order on
  Sonarr 5, locks a title and sees it in each client after a refresh,
  connects the server to Sonarr and Radarr and finds the command a lock
  sends in their history, seeds an empty catalogue from their libraries,
  and has Plex add the provider, make an agent of it and scan a film and a
  series. Plex's own API needs no token on a server nobody has claimed; the
  script uses none and documents the two ways to a claimed one.

### Changed

- A 429 says when to come back (`Retry-After`), and for the per-address
  limit its quota (`RateLimit`, `RateLimit-Policy`).
- Where to watch shows four services a group, the rest behind a count. On a
  streaming platform, an episode timed at midnight UTC is "available on" its
  day, with no clock.
- A person's page agrees in French with TMDB's gender (`gender` in the API);
  a biography is set a paragraph to a line, its *emphasis* as emphasis. A
  keyword wears a link's chip.
- A film's own calendar lists every release, a day each, under UIDs
  `release-{id}-{cinema|digital|physical}`: an app subscribed to it replaces
  its one event once.
- CI checks the dependency tree with `cargo deny`, audits `Cargo.lock`
  weekly and whenever it changes, builds with the minimum Rust version, and
  scans the image with Trivy, reported to code scanning without failing the
  run.
- A picture's address, typed or pasted into the picker, is kept as the
  browser reads it: parsed, of `http` or `https`, and written back whole —
  the same address the preview shows. A line that parses as no address, or
  as one of another scheme, is not offered for keeping.
- The TMDB and TheTVDB relays write a text locked for one language alone
  (*this language only* in the editor, `language` on the API) into the
  documents in that language. A text locked in every language — every lock
  made before this version — is written only into those in the catalogue's
  language, as the TMDB relay did: a German Jellyseerr is still answered
  TMDB's own German. TheTVDB's relay, which wrote it into a translation in
  any language, does the same now.
- The webhook settings are gone: at the first start of this version,
  `webhooks.url` and `webhooks.events` become a destination of the
  Notifications page — *Webhook*, of the kind *JSON, as before* (`json`),
  with the same address, events and body — if an address was set and no
  destination exists, and are then removed; the settings API refuses them as
  unknown. `POST /api/v1/admin/webhooks/test` goes too, in favour of
  `POST /api/v1/admin/notifications/{id}/test`, one test per destination;
  `GET /api/v1/admin/webhooks/events` stays.
- A title locked in every language is every language's name for the work in
  the lists of translations Sonarr and Radarr read as well. The original
  title Sonarr v5 is given stays the one the work was made under, or a
  locked original title.
- The pictures beside the `.nfo` documents go by the names Kodi and Plex
  both read. Where the two differ — a season's poster (`season01-poster.jpg`
  for Kodi, `season01.jpg` for Plex) and an episode's still
  (`S01E01-thumb.jpg`, `S01E01.jpg`) — the picture is written once and the
  second name is a hard link to it, the same bytes on the disk; a disk that
  cannot link, a network share or FAT, is given a copy.
- Skyhook is read in its second edition, the one Sonarr v5 reads
  (`/v2/tvdb/shows/eng/{id}/official`, `/v2/tvdb/search`), and in its first
  only when the second answers with an error: a series it holds now brings
  every language TheTVDB names it in, each season's own title and the title
  in the series' own language. Episode ids are read under either name the
  editions use (`tvdbId` or `metadataId`), so a mirror of this server is
  read as well as the real service.
- `AMS_PROVIDER_PRIORITY`, `AMS_REFRESH_CONTINUING_TTL` and
  `AMS_REFRESH_ENDED_TTL` only give `sources.priority`,
  `refresh.ttlContinuing` and `refresh.ttlEnded` their first value, as
  `AMS_REFRESH_INTERVAL` does for its setting: once a setting exists, the
  variable is not read again. The two intervals are held to the settings'
  ranges at start — a minute to a year for the first, a minute to ten years
  for the second — and a value outside them stops the server, naming the
  variable.
- AniList's tags stay beside TMDB's keywords. Keywords are gathered from
  every source, each once whatever its case, where the first source with any
  gave the whole list, so AniList's tags went the moment TMDB answered.
- A rating from Radarr's service is filed under the United States when it
  has one there, rather than under the first country it lists, which was
  Argentina.
- `episodes` in `GET /api/v1/calendar` is deprecated: it repeats the
  episodes `entries` lists beside the films, the site no longer reads it,
  and a later version will drop it.
- CI runs the Playwright suite: a job builds the interface and the server,
  starts it on a new SQLite database, fills the catalogue with
  `scripts/e2e-seed.sh` — the 32 works the suite was written against,
  imported the way the Discover page does — and runs the desktop project and
  the server-wide specs. A failed run keeps Playwright's report and prints
  the server's log. It needs `TMDB_API_KEY` and `TVDB_API_KEY` as repository
  secrets (`FANARTTV_API_KEY` adds the artwork) and stands aside, saying so,
  on a run given none, a fork's pull request.
- CI runs the tests that open a database against PostgreSQL as well as
  SQLite, each on a database of its own, and with them a test that says the
  two migration sets build the same schema — tables, columns, keys, indexes,
  foreign keys, the values a `CHECK` allows, triggers. What the engines
  differ in on purpose (SQLite's FTS5 search table, PostgreSQL's `pg_trgm`
  indexes) is listed in the test with its reason, and fails it once it stops
  being true.
- Every compose file gives the server twenty seconds to stop
  (`stop_grace_period: 20s`): a stop takes up to fifteen — the doors drain,
  the background tasks end, the database's connections are handed back, five
  seconds each — and `docker stop` waits ten before it kills.
- The tasks page's history is a page at a time — fifty runs, and *Load
  more* — read under the day each ran on (*Today*, *Yesterday*, then the
  date), with a day's failures counted beside its name, instead of a hundred
  runs in one block after which the older ones were gone. *Failures only* at
  its head asks for those, and a history with nothing failed says so.
- The dashboard counts the locked fields last and small, among the other
  figures, instead of as the largest thing on the page. The explanation of
  locking folds to its title and stays folded where the reader left it, and
  the banner of failed refreshes is the first line of the list of what there
  is to do.

### Fixed

- A background loop that panics or returns is said so and started again,
  after a wait that doubles up to five minutes, rather than stopping in
  silence until a restart.
- `/v1/movie/changed` names the films changed here too — fetched again, a
  lock put on, changed or lifted — with or without TMDB. The parts of
  `/v1/movie/collection/{id}` name their collection, which carries its
  pictures.
- A long series' row of season numbers scrolls back to its first seasons on
  a wide screen.
- A season's poster was never written beside the `.nfo` documents: the
  export looked for the seasons' pictures among the work's own, so no season
  poster was written and no season thumb named in the series' document. The
  specials' poster is named `season-specials-poster`, as Kodi and Plex name
  it, and not `season00-poster`, which neither reads.
- A `.nfo` marks exactly one identifier as the default, the one Plex's NFO
  agent builds a work's identity from. A series known by IMDb alone, a film
  known by TheTVDB or Fankai alone and an episode known by TMDB alone had
  none.
- A work added to a hand-made selection keeps the day it joined through
  every later save; each save used to date every member afresh.
- The form for an entry by hand no longer says that an external identifier
  makes the entry refreshable, which an entry made by hand never is. It says
  what the identifiers are for: what Sonarr and Radarr find the entry by,
  and where its links lead.
- Radarr's crew is no longer filed as cast. A film made from Radarr's
  service alone listed its composer and its editor among the actors; its
  directors, writers and producers are kept, and the rest left out.
- A migration added between two builds is read into the binary.
  `cargo build` and `cargo test` went on with the schema from before it
  until something else in the crate changed.
- Plex is given the day in cinemas a person fixed, whichever country it asks
  in (`X-Plex-Country`, `tmdb.watchRegion`): the day that country's releases
  give came in its place, and a lock on the date did nothing there. The day
  online and the day on disc are read the same way.
- A picture sent up and chosen as a selection's cover is kept when it is
  taken off the work it was sent for, and by the sweep. A cover did not count
  as naming it, so the picture was deleted and the selection shown without
  one.
- A destination that does not answer no longer holds up the others. An
  address that times out, or is never connected, is posted to once, and what
  else is due to it is put off as that try was, each delivery by its own
  schedule; one destination is posted to a delivery at a time, in the order
  they are owed. Four posts at once, fifteen seconds each, kept every other
  destination waiting behind a dead address.
- A Sonarr or a Radarr that does not answer is asked once when works are to
  be told of it, not once for each: the first is written down as failed, the
  rest wait for the next pass, and the log says so once. It had a timeout, a
  failed row and a warning for every work.
- A title or an overview somebody wrote for the language Sonarr 5 or Plex
  fall back to is the one they are given, and is said locked, as it is for
  the language asked; the fallback no longer takes the translations to have
  been made to carry the locks already.
- A selection's cover is refused at an `http://` address, and says why: the
  site loads no picture over http, so the cover was kept and shown as a gap.
- A `.nfo` leaves out U+FFFE and U+FFFF, as the feeds and the Kometa file do:
  a title carrying one made the whole document unreadable to a strict XML
  reader.
- Sonarr 5 takes this catalogue's titles into its scene mappings. Each
  mapping the server adds to `services.sonarr.tv`'s list now carries a
  `mappingId` — `ams-` and twenty-four hexadecimal digits, the same for the
  same series and title on every answer. Sonarr 5.0.0.2635 keeps its list by
  that field and skipped, with a warning, every mapping without one: all of
  this catalogue's. Sonarr 4 reads no such field. Found by running a real
  Sonarr 5 against the server.
- A series asked for in a language whose translation has an overview and no
  title — TMDB leaves the name out where it is the one the series already
  goes by, as Breaking Bad's and Stranger Things' in French — is listed in
  that language among its `translations` for Sonarr 5, under the title the
  answer gives. The entry was left out, and the overview with it, where the
  real Skyhook lists one.

### Security

- A key kept for your own Sonarr or Radarr goes to the address it was given
  with and to no other: a test or a save at another scheme, host or port
  needs the key typed again, and an address removed takes its key along.
- A redirect from your own Sonarr or Radarr is followed only to the same
  origin — scheme, host and port — and so is one from MyAnimeList's client.
  Another port or another scheme of the same host was followed, with the key
  (`X-Api-Key`, `X-MAL-CLIENT-ID`) along.
- Kometa's metadata file, and the text file and the feed of a private
  selection, are read with a key limited to reading when it is an editor's or
  an administrator's: the address given to a tool no longer has to carry a key
  that could edit the catalogue. A key of the server's still needs the write
  scope, and a member's key has no such reading to lend.
- A token kept for an ntfy or Gotify destination goes to no other server and
  no other kind of destination unless it is given again, and a Standard
  Webhooks receiver at a new address is given a signing secret of its own.
- The Plex provider reads a match only from a body sent as
  `application/json`, follows a few of the ids it names, each once, and
  fetches and keeps nothing for a caller who may not see works for adults.
- With each client's own key relayed, a key issued here is refused wherever
  `Authorization` carries it, whatever its scheme or case, and is never
  handed on beside a client's own token.
- A notification destination's address is never shown whole — the API and
  the page show its scheme, host and port, since the token of a Discord,
  Slack or ntfy address is in its path — and signing secrets and tokens are
  write-only; none is written to the log, and the audit trail names a
  destination, never its address or token. Webhooks are posted without
  `HTTP_PROXY`, through the resolver that refuses loopback, link-local and
  cloud-metadata addresses (a home network's own are fine), and a redirect
  is not followed: an address that answers 3xx has moved.
- rustls 0.23.46, for RUSTSEC-2026-0346 (a session's `Debug` showed its TLS
  secrets), -0347 (data sent on after an ECH rejection), -0348 (a compressed
  certificate inflated to 1 GiB before authentication) and -0349 (an
  unauthenticated ServerHello downgrading later key exchanges). The web UI's
  build takes source-map-js 1.2.2 (GHSA-68fv-2mgg-jv7q); nothing of it is
  shipped.
- `cargo audit` and `cargo deny` set aside RUSTSEC-2026-0367 to -0369, in
  `zip`'s extraction: `zip` 8 serves only the build of the Swagger UI, from
  an archive vendored in a crate Cargo.lock pins by checksum, written out
  without the functions at fault. No `utoipa-swagger-ui` takes the fixed
  `zip` 9 yet.

## [0.7.0] — 2026-10-05

### Added

- The schedule has a month view (`/calendar?view=month`): a grid of the
  month's days, Monday first, each with what airs on it — three at most, the
  rest a step into the week — and today marked. On a phone the days carry a
  mark an episode and a tap opens the week at that day. The week stays the
  default; a switch in the heading goes between the two.
- A work at random. The browse page draws one under the filters as they
  stand, from the count it already holds; the command palette offers one from
  the whole catalogue.
- Recently viewed. The front page keeps a shelf of the works opened lately,
  and the command palette lists them before anything is typed — kept in the
  browser alone, sent nowhere, cleared with one button.
- A work's page offers to share its address: the system's share sheet where
  there is one and a finger, the clipboard elsewhere, with the copying said.
- A poster that cannot be shown — no picture, or one whose address no longer
  answers — gives way to a drawn stand-in: the title's initial in the display
  face, the kind, the title. Wherever a poster can be missing, at every size.
- Opening a work from its card is drawn, where the browser draws view
  transitions: the poster travels onto the page's plate and the rest crosses
  over. A reader who asked for less motion, or a browser without the API,
  arrives as before. A card asks for its work as soon as a pointer rests on
  it, so the page is there by the time it is opened.
- The web app manifest names three shortcuts an installed app offers from its
  icon: the catalogue, the schedule, the season chart.
- `original_language` on `/api/v1/items` and `/api/v1/facets` takes several
  codes, comma-separated (`ja,jpn`): the works made in any of them.
- A season's poster is chosen: `season:N / primaryPoster`, a lock like the
  work's own, by the address of one of the season's pictures — or of any
  picture, brought back under the season when its sources no longer list
  it. The season's page, the season chart and Sonarr lead with it. Set from
  the season's own panel in the editor, through the one picker every picture
  is now chosen with: the work's own pictures at the shape wanted, filed by
  this season, the work and the other seasons; a file, dropped, pasted or
  picked, kept by this server; or an address, previewed first. The same
  picker sets an episode's picture, the work's poster and background from
  the editor's masthead, and adds a picture to the work.

### Changed

- The site's navigation offers *Selections* — in the bar, the catalogue's
  panel, the phone's menu, the footer and the command palette — only while
  there is a selection to show. A way to an empty page was no way.
- The figures page says genres in the reader's language, counts a language
  once however many ways its providers spell it (`ja` from TMDB, `jpn` from
  TheTVDB were two bars of *Japanese*), and every bar leads into the
  catalogue narrowed to what it counts.
- The browse page's language filter offers each language once too, asking for
  every spelling at once.
- The dashboard's health card no longer repeats the last runs the panel above
  it lists.
- The lock on a public card shows only where a source could be overruled, as
  the administration already had it; captions under posters are set at 12px.
- The editor's artwork tab keeps to the work's own pictures: a season's are
  decided on the season's panel, and one line counts them and leads there.
  The forms that added a picture by address or by file give way to the
  picker.
- The calendar reads the episode text held in the language asked for in
  one query for every series in the window, not one each; the figures page
  is kept a while, as the facets are.
- `AMS_REQUEST_TIMEOUT`, `AMS_REDIS_TIMEOUT_MS`,
  `AMS_DATABASE_MAX_CONNECTIONS` or `AMS_DATABASE_ACQUIRE_TIMEOUT` at zero,
  and `AMS_TMDB_SEARCH_LIMIT`, `AMS_REFRESH_INTERVAL` or
  `AMS_REFRESH_BATCH_SIZE` outside what their settings hold, are refused at
  start, naming the variable — as is a surface policy that is none.
- `AMS_ALLOWLIST` still set, and different from the list on the Access page,
  is said at every start: it only ever gave the list its first value.
  `compose.yaml` and `compose.multi.yaml` no longer set it, and
  `compose.integration.yaml` names its clients' addresses rather than the
  network Docker's gateway is on.
- `compose.multi.yaml` keeps its media in Garage: the MinIO images it pulled
  are no longer published.

### Fixed

- A work read while an edit was being put on it from another request could
  be kept in the cache a moment too old, and be answered without the edit
  until the cache let it go. What is read across a write is now answered
  but not kept. Among several instances, a work read while another instance
  wrote it could reach the cache server after that instance's forgetting, and
  be served as it was before for the cache's hour. The copy is kept only once
  the cache server has it and nothing was written meanwhile, and taken back
  otherwise; the word of a work written elsewhere forgets the cache server's
  copy as well as this memory's.
- Un-starring a picture uploaded here, unlocking it, or unlocking every
  field deleted the file while the work still showed it — or while a
  season, an episode or another work still named it. An upload is now
  deleted only once nothing names it: no picture of any work, no theme, no
  lock. Taking a copy away by its id takes only one of that work's own.
- A sweep, a reset or the removal of a copy could delete the file of a
  picture being stored at that very moment — after a reset and "store
  everything", most of them — leaving it broken until the next reset. A
  picture's row names its file before the file is written, a file taken in
  between is put back, and the sweep asks again, of the rows and of the
  store, just before it deletes anything. A file the store will not delete
  is counted and passed by instead of ending the sweep, and a removed
  copy's row goes before its file, never leaving a row that names nothing.
- `/media/{key}` answers a range in another unit, one that does not parse,
  or several at once with the whole file rather than `416`, and a range
  that runs past the end with what there is; its `304` says the `ETag` and
  the caching a `200` would; `If-None-Match` compares weakly, `If-Range` is
  honoured, and `HEAD` reads nothing of the file. A file is served as its
  key's extension says.
- "Forget every copy" holds off fetching while it forgets — on this
  instance, and "store everything" on any other — where a fetch that began
  in between could bring back copies only the index knew of.
- A search for `_` or `%` found every work, and `a_c` found `abc`: a term is
  matched as typed. One with nothing a slug could be made of no longer
  finds every work called *Untitled*. A term, a keyword, a status or a
  network is at most 200 characters, and genres or original languages at
  most twenty, rather than a statement the engine refuses.
- The schedule, `calendar.ics` and `airing.atom` compare an episode's time
  as an instant: a time locked by hand with its zone (`21:00:00+02:00`) or
  its fraction landed on the wrong day, in the wrong order.
- A season, an episode or a work entered by hand is checked as the same
  fields are when locked: a day as a day, a runtime and an absolute number
  not negative, a picture's season one the series has, a language the shape
  of one, at most fifty genres and fifty AniList or MyAnimeList entries. A
  work entered by hand with an identifier another work goes by is refused
  where it is written, so two made at once can no longer both have it; and
  a list is written with its members in one go.
- The health check reads the server's own configuration — every name the
  bind address goes by, an empty variable as unset, the address it is bound
  to when it listens on one interface — and `/health`, `/ready`, `/ca.crt`
  and `/trust-ca.sh` answer under whatever name they are asked: with
  `AMS_ALLOWED_HOSTS` set, the container no longer turns unhealthy, nor a
  client's trust script fails, for asking by address.
- A fingerprinted bundle no longer built answers `404` rather than the page,
  which the browser then refused as a script; `/api/`, `/v1/`, `/3/` and the
  other API roots answer the API's `404`, not the interface.
- A setting the database could not store is a `500`, logged, rather than a
  `400` that handed the driver's message to the administrator.
- Reading one's own keys (`GET /api/v1/account/keys`) no longer empties the
  session cache of every instance.
- The request metrics count the TheTVDB and AniList relays, the media kept
  and the authority's files under names of their own, and
  services.sonarr.tv's list as Sonarr's, where they were the interface's or
  Radarr's.
- The TMDB relay writes into a title's document only the fields a person
  locked, as the TheTVDB and AniList relays do. One lock on a work — a
  poster, an episode's title — replaced TMDB's whole document with the
  catalogue's text, dates, runtime and status, and every genre with one
  whose id was `null`. The text — the title, the overview, the homepage, the
  genres' names — is written only for a client that asked in the
  catalogue's language: a German Jellyseerr is answered TMDB's German, not a
  lock written in French. A locked genre keeps TMDB's id; one TMDB has no id
  for leaves TMDB's genres as they came. Only a whole document (`200`) is
  patched, and only the fields it carries.
- The AniList relay matches an entry by MyAnimeList's id only when the entry
  says it is an anime — its type, its format, or a count of episodes, a
  season or a duration. MyAnimeList numbers anime and manga apart, in
  numbers that overlap, and Yamtrack's import asks both lists in one query
  without either: Death Note's manga took One Piece's locked title and
  poster, and Yamtrack kept them. A media's tags, which say whether they
  are for adults as a media does, are no longer taken for entries.
- A refresh that some providers did not answer — an error, a timeout, a
  `429`, a queue that was full — was written as complete, for six hours or
  for a week: TMDB's numbering under a TheTVDB id when TheTVDB or Skyhook
  failed, a season TMDB could not fetch written with no episodes (which
  Sonarr then deletes, files and all), the adult flag cleared when AniList
  or MyAnimeList did not answer. What each one gave the work before is now
  put back in its place — values, pictures, translations, ratings, the
  episode list it numbers, a season's episodes — the adult flag stands, and
  the work is written as refreshed in part: the providers that failed are
  its refresh error, and it is tried again within six hours, or sooner
  near an air date. TheTVDB's answer counts as failed when its episodes
  could not be read, rather than as a series with none.
- A season or an episode added by hand was written over by the next
  refresh once a provider listed the same number: its title, its date, its
  still. It now stays as it was typed, on SQLite and on PostgreSQL.
- TheTVDB's season pictures were never kept: they name their season by
  `seasonId`, which was not read. They are now filed under the aired
  order's season it names, and those of the DVD or absolute orders left
  out.
- A run this process started in its first half-minute — the anime list's
  import, at twenty seconds — was closed as failed by the cleanup of the
  runs a crash left open, then succeeded. Only runs opened before the start
  are closed now.
- The scores, the runtimes and the order of pictures a provider gives can no
  longer overflow: a sum past what they hold panicked a debug build and
  wrapped a release one.
- A page that throws no longer takes the whole app with it. A value that was
  not what the page expected — an answer that was not a work, or a file that
  is gone after the server was updated under an open tab — left a blank
  window, bar and all. The page now says something went wrong and offers to
  try again, with the bar or the sidebar where it was; where the cause is a
  file that is gone, trying again reads the page afresh.
- *Collections*, in the browse panel and the phone's menu, leads to a page
  and not to the 404 it led to. The collections have a page of their own at
  `/collections`; the selections' page keeps its section of them, and a
  collection's way back leads to the new page.
- The command palette keeps the keyboard inside while it is open. It was a
  `div` that said it was a modal: Tab walked on to the links behind it. It
  is now the browser's own modal dialog, so the page behind is out of reach
  and Tab stays on the field; Escape and a press on the dark around it close
  it as before. An editor is offered the catalogue's pages and no longer
  those of the administration it cannot open.
- A key or a password shown while another is on screen is not already marked
  *Copied*. The panel kept what it had last copied across to the next
  secret, so a key issued beside the first looked copied when it was not,
  and could be dismissed unread: it is shown once, and a lost key has to be
  issued again. A second password reset on a member did the same.
- Copying an import address the browser refuses to copy says so and leaves
  the address selected. The fallback read the click's target once the click
  was over and threw, so the address Sonarr and Radarr import from was
  neither copied nor selected.
- The identity provider's settings say so when they cannot be read. A failed
  read left a skeleton on the page for as long as it stayed open.
- The draw on the browse page no longer does nothing without saying so. It
  drew from the count of the last filters while the new ones were loading,
  and an offset past the new count found no work; it now waits for the list,
  counts again when it comes up short, and says when there is nothing to
  draw.
- Saving a text list in the editor no longer splits an entry that has a
  comma in it: a keyword like *Hello, World* came back from the box as two,
  whether or not it had been touched. Such an entry is shown in quotes, and
  one typed in quotes stays whole.
- An identifier typed on the editor's *Elsewhere* tab has to be a whole
  number. `81189x` locked 81189 and `1e5` locked 1, without a word.
- The work editor's tabs point only at the panel that is open. Each named a
  panel that was not in the page unless it was the selected one.

### Security

- An address a picture or a theme is fetched from is judged at every
  redirect: one to this machine, to a cloud's metadata service, or to any
  address only the server can reach is not followed — written as an address
  too, in any of its spellings (`2130706433`, `[::ffff:7f00:1]`, NAT64,
  6to4), which never reached the resolver that refused such names. The
  addresses refused now take in AWS's metadata over IPv6 (`fd00:ec2::254`),
  Alibaba's `100.100.100.200`, Azure's `168.63.129.16`, multicast and
  `0.0.0.0/8`, and these fetches no longer go through `HTTP_PROXY`, a proxy
  resolving the names past the check. The NFO export fetches through the same
  client, writes a picture or a theme only when the bytes are one, and reads
  no more than one may weigh. The providers' client judges every redirect as
  the media client does: a hop written as an address only this server can
  reach is refused in any of its spellings, and so is a name that resolves to
  one, unless it is an upstream the configuration names. MyAnimeList's client
  id, a header of its own, is no longer carried by a redirect to another
  host.
- A private network stays reachable for a picture mirror kept at home;
  `AMS_MEDIA_PRIVATE_NETWORKS=false` refuses `10/8`, `172.16/12`,
  `192.168/16`, `100.64/10` and IPv6's unique-local `fc00::/7` — where
  Tailscale and OpenWrt number a network — to the media store and the NFO
  export.
- What an address answered when a picture could not be fetched — a status,
  a type, a connection refused — is shown to administrators alone; an
  editor is told what kind of trouble it was. Any address a writer cares to
  type was otherwise a way to map the network around the server.
- A thumbnail is made one picture at a time, and none of a picture past 36
  megapixels, which is served as it is; a picture past 16,384 pixels a side
  or 120 megapixels is not kept at all. Four large pictures decoded at once
  could take more memory than a small server has. A fetch is counted as it
  starts, so a picture that brings the server down is given up after five
  tries rather than taken again at every start; one a decoder panics on is
  kept without a thumbnail.
- A `language` is a language tag — two or three letters, then at most a
  region or a script: `fr`, `fra`, `pt-BR` — wherever it is asked for: a
  work, the catalogue, the calendar, a person, the collections, a list, the
  season chart, Sonarr's shows and search. Anything else is answered `400`;
  the feeds, which a calendar app polls for years, read it as none. It was
  the key episode text is filed under, a segment of the path TheTVDB was
  asked on with the operator's token, and a line in the log, so a path or a
  query in its place reached other TheTVDB addresses, and every new string
  was a season's worth of calls and a row kept for good: anybody who could
  open a work's page could spend the operator's TMDB and TheTVDB quota on it,
  one new language at a time. What was filed under a key that is not two or
  three letters goes on upgrade. A work's episode text is fetched only in a
  language the code tables know, and in at most eight between two of its
  refreshes; a ninth is served what is held in it.
- The collections and a person's page ask TMDB in the language asked for
  only as far as it is one TMDB has, by its two letters — the reader's own
  otherwise — so `en-AA`, `en-AB`… are one answer kept, not one call to TMDB
  for every collection held on every request; and an answer that failed is
  not asked for again for five minutes.
- A lock on a work's identity — adult, its slug, its identifiers — is
  written to its row in the lock's own transaction, by an import of locks
  as by an edit by hand, so a work locked adult leaves every list, the
  calendar, the feeds and the clients' lookups at once; a slug or an
  identifier another work holds refuses that lock. The row now follows the
  adult lock whatever wrote it last — a sync from chosen sources included —
  and every work is listed again once, which puts right a work locked adult
  before its row followed. Lifting such a lock brings the work's refresh
  forward to now.
- `/stats` counts for a reader what the lists show them — works switched on
  and, as their adult policy has it, not for adults — and tells keys,
  locks, the journal, the jobs and the caches only to whoever maintains the
  catalogue. A list's count of works leaves out, for a reader kept from
  them, those for adults.
- A work's raw provider documents, its locks and its `.nfo` are refused,
  as the work is, to a reader it is switched off for or kept from by the
  adult policy; and the locks no longer name who set them to anybody but
  whoever maintains the catalogue.
- Clearing every setting of a key or of a rule is written in the journal,
  by the keys it cleared: dropping a key's `adult.clientPolicy` hands it
  the adult titles back.
- A burst of sign-ins no longer takes the memory argon2 needs for each at
  once: passwords are checked a few at a time — as many as the machine has
  cores, from two to eight — and an attempt left waiting five seconds for
  its turn is told to come back (`429`), nothing recorded. An account that
  failed `AMS_SIGNIN_FAILURES_PER_ACCOUNT` times (10) in fifteen minutes is
  refused without being checked, from wherever the attempts come, until a
  sign-in goes through or the window closes. With passwords off, any other
  name takes as long to refuse as the one `AMS_ADMIN_USERNAME` names.
- The rate limit, the record of callers and the lookups of their names count
  an IPv6 client by its /64, as sign-ups already did; four lookups at most
  run at once, and past that a name is not looked up.
- Every `X-Forwarded-For` line is read, in order, as one list — HAProxy adds
  a line of its own after the client's, and only the client's was read — and
  a hop that is not an address, or not text, leaves the client unknown
  instead of making it the proxy, whose own address is usually allowed: an
  unknown client is refused by every allowlist, counted in one rate-limit
  bucket with the others, and journaled as the proxy's address with a note.
  A request forwarded by a proxy missing from `AMS_TRUSTED_PROXIES` is
  refused on the address-guarded surfaces, with a warning naming the proxy.
- A change carried by the session cookie — or, on the native API under
  `allowlist` or `open`, by the browser's address — is refused (`403
  cross_site_request`) when the browser says another page asked for it: a
  `Sec-Fetch-Site` other than `same-origin` or `none`, or, from a browser too
  old to send one, an `Origin` that is not this server's, `AMS_PUBLIC_URL` or
  one of `AMS_CORS_ORIGINS`. Every other application on the same host or
  domain is the same site, and its pages could post here with the cookie.
- Each door holds `AMS_MAX_CONNECTIONS` connections at once (1024), and
  gives a connection `AMS_HEADER_READ_TIMEOUT` seconds (30) to say what it
  wants — its first bytes, a request's head — and to sit idle between two
  requests; an idle HTTP/2 connection is pinged. A connection that sent
  nothing was held for ever, and a few thousand of them took every
  descriptor the process had. A stop drains every door at once, the
  clients' included, for five seconds at most.
- Release builds unwind a panic rather than abort: a handler that panics
  answers `500`, as the panic layers were there for, instead of taking the
  whole server down, and a panic while refreshing one work fails that work,
  not the sweep.
- `Permissions-Policy` on every answer, `Cross-Origin-Opener-Policy` on
  pages, and `Strict-Transport-Security` (a year) where a request came in TLS
  — this server's own, or a trusted proxy's word; the security headers also
  on the `504` and `500` the timeout and the panic layers make, and on the
  documentation's redirects. The clients' door answers with a content
  security policy that lets nothing run. The interface's lets a picked file
  be previewed (`blob:`).
- The session cookie is `Secure` too where a trusted proxy says the request
  reached it in `https`; two session cookies on one request — a second can
  only have been planted beside this server's — sign it in as nobody.
- What is logged has its secrets masked: the values of `api_key`, `apikey`,
  `token` and their like in any address an error repeats, what follows
  `Bearer` or `Basic`, the password of an address, the keys and passwords the
  configuration holds. The address of a webhook — the secret that lets anyone
  post to a Discord or Slack channel — is no longer written to the log when a
  delivery fails. The request span records no query value; a failed sign-in's
  username is logged quoted, its line breaks escaped; the configuration's
  debug print shows no secret.
- `trust-ca.sh` refuses an authority fetched over plain HTTP unless
  `AMS_CA_FINGERPRINT` pins it or `AMS_CA_INSECURE=1` accepts the risk.
- A person's key paused by an administrator stays paused until an
  administrator resumes it: its owner can no longer resume it from their
  account.
- A key's `expiresAt` is a time — RFC 3339, or a date — refused when it
  cannot be read or has passed, kept in UTC and compared as a time:
  `31/12/2026` sorted after every date and never ran out.
- Changing or resetting a password, closing a session, and an account
  taken out of service forget the sessions remembered after the rows go as
  well as before: a request read in between could keep a closed session
  alive in the cache for its lifetime.
- A member can sign out. The way out was in the administration alone, so a
  reader with a plain account — which is what everybody who registers or is
  invited has — had none: on a shared machine their session, their account
  page and their keys stayed open to whoever sat down next. It is now in the
  catalogue's bar and its phone menu for anybody signed in. The account link
  in the bar keeps its word for wide screens, to leave it room.
- Signing out, or changing a password, forgets the shelf of recently viewed
  works. It stayed in the browser, so a work an editor had opened — switched
  off, or kept from the public — showed on the front page and in the command
  palette of whoever used the browser next, anonymous visitors included.
- The members' page acts on what it shows. A selection was kept across
  searches and filters and went on to the accounts the page no longer
  showed: picking one account, searching for another and setting the role to
  *Administrator* made both administrators, and approving, disabling and
  deleting did the same. An account a new search or filter takes off the
  page now leaves the selection, the delete dialog names the accounts it
  deletes, and the role is given by *Apply* — a select that acted on
  `change` gave it on a single arrow key.
- Choices that are written the moment they are made are not made by an arrow
  key. On *Opening & APIs* (the site private or public, how people sign up,
  the role a new account is given) and on a member's role and status, the
  arrow keys move along the options and Space, Enter or a press chooses. The
  browser's own radios chose with every arrow, and one stroke made a private
  site public or a member an administrator.
- A crafted address no longer reaches the API as a path of its own.
  `/work/..%2Fstats` asked for `/api/v1/stats` and showed what came back as
  a work, which threw while the page rendered. The ids and slugs the router
  hands over — a work's, a collection's, a selection's, a member's — are
  encoded wherever they go into an API path, and a segment of dots is
  refused.
- A genre named like an object's own property — `constructor`, `toString`,
  `__proto__` — no longer breaks the catalogue for a French reader. Looked
  up in the table of French genre names it came back as a function, and the
  genre filter threw as it folded and sorted the names, which took the page
  with it. The tables are asked for their own keys only: those of
  `labels.ts`, the footer's credits and the interface's dictionaries — the
  kinds in a gallery, a relation's type, a status.
- Signing in goes back only to a page of this site.
  `?next=/.//evil.example/x` was let through as `//evil.example/x`: the
  router refused to follow it, but only once the session was opened, so the
  form reported a failure for a sign-in that had worked. The address must be
  one path — a single leading slash, no backslash or control character, no
  `.` or `..` segment — and anything else lands on the usual page, as it
  does for the single sign-on button.
- The TMDB relay asks TMDB with the client's `User-Agent`, `Accept` and
  `Accept-Language` and nothing else it sent, as the other relays do. Every
  header but a short list travelled: a `Range`, which TMDB's edge answers
  with a fragment — and any `2xx` was kept, under a key shared through the
  cache server, so one caller could have every Jellyseerr served a byte of
  `/3/configuration` for a day — `X-Forwarded-For`, `Referer`, `Origin`.
  Only a whole document (`200`) is kept now, under a key that holds the
  headers that may change it, and the caller's validators go to TMDB only for
  an answer neither kept nor patched. TMDB's word on cross-origin reads, and
  an address of its own that would name the operator's key, are no longer
  handed back.
- What mints or reads a TMDB session — a request token, a guest session, an
  account's pages, anything asked with a `session_id` — is relayed but never
  kept: every caller was handed the same request token for six hours, and a
  person's session id was part of a key kept in the cache server.
- A parameter this server sets on the TMDB relay's request (`api_key`,
  `include_adult`) is told by its decoded name: `include%5Fadult=true` was
  left out of the key the answer was kept under but sent to TMDB ahead of
  this server's own. A parameter given twice keeps its order in the key, as
  the services read it.
- The TMDB relay reads TMDB's answer as the other relays read theirs, at
  most 16 MiB, and a body cut short no longer writes the address asked —
  the operator's TMDB key in its query — to the log. It marks its calls as
  this server's, and a call that came round a loop through the resolver is
  answered `508 Loop Detected` instead of asking itself again until the
  rate limit or the timeout ended it.
- TheTVDB, Radarr's service and Fanart.tv are asked with each value put
  into an address encoded as one segment of it, whatever the value holds.
- What a provider says when it answers with an error is read to 64 KiB at
  most, and kept to its first 300 characters: the body was read whole,
  bounded only by the timeout, and stored whole as the work's refresh
  error.
- A provider that answers `429`, or `503` with a `Retry-After`, is left alone
  for as long as it asks — a minute at most — by every request at once, and
  the request it refused is sent again once after a short wait. TheTVDB,
  Skyhook, Radarr's service and Fanart.tv are asked eight requests at a time
  at most; a Radarr bulk refresh of a hundred films was a hundred at once to
  each.
- When TheTVDB refuses to sign this server in — a wrong or rotated key, a
  missing PIN, TheTVDB down — the sign-in is not tried again for a minute,
  and the TheTVDB relay answers the calls made with the operator's key `503`
  for a minute, then two, up to ten while the refusals go on, rather than
  signing in again on each one: every call a client made was another sign-in
  with the operator's key, one after another, which TheTVDB rate-limits and
  may lock the key out for. A refused token is renewed once a minute at most.
- Among several instances, the settings and the network rules are read
  again every minute, with the caches' generation and epoch: a word lost on
  the cache server's channel left an instance on the old policy — the site
  public, an address range let in — until it restarted.
- What comes off the cache server is weighed first: a relayed document kept
  there is served only as JSON or plain text with a status that is one; a
  generation or an epoch far ahead of this instance's, a key no instance
  writes, a sender or a run that is not an id, a message longer than any
  instance sends, are not taken; and another instance's word of a picture
  kept is believed only for a key of this server's and the type its extension
  stands for.
- An original only the Fankai wiki names, which anybody can edit, is taken
  for one for adults — kept from readers who may not see those — unless
  AniList or the work the catalogue holds under that entry says otherwise.

## [0.6.0] — 2026-10-04

### Added

- TheTVDB's v4 API is relayed under `/v4/*`, in `api4.thetvdb.com`'s place,
  for the clients that ask TheTVDB themselves — Yamtrack, Jellyfin's plugin,
  Kodi's scraper. A request is handed on to TheTVDB and its answer handed
  back with the fields locked here written in: a series' or a film's name,
  overview, year, dates, status, runtime and chosen poster on its record,
  its name and overview on its translations, an episode's title, overview,
  date, runtime and still in the aired order and on its own. A client signs
  in with a key issued here (`POST /v4/login`) and is answered that key as
  its token; TheTVDB is then asked with this server's own key in its place,
  and the client's copy never leaves. With `AMS_TVDB_AUTH=allowlist`, a
  client's own TheTVDB key is signed in with as it came, and its token
  travels on. Reads only, and nothing of the operator's own account; what is
  answered with this server's key is kept a while, as the TMDB relay keeps
  TMDB's. `AMS_TVDB_PASSTHROUGH=false` turns it off; `api.tvdb` switches it
  on the access page.
- AniList's GraphQL is relayed in `graphql.anilist.co`'s place, on the
  clients' door, for the clients that import or track through it. A query is
  handed on and its answer handed back with the title, description, genres
  and pictures locked here written into every entry it carries — found by
  AniList's id or by MyAnimeList's, whichever was asked. Somebody's own
  AniList token travels with the query; a key of this server never does; an
  answer to a signed query, to a mutation, or about somebody's lists is
  never kept. AniList's rate limit is handed back as it answers it. By
  address (`AMS_ANILIST_AUTH=allowlist`), since AniList has no key a client
  could present; `AMS_ANILIST_PASSTHROUGH=false` and `api.anilist` as above.
- The clients' certificate carries `api4.thetvdb.com` and
  `graphql.anilist.co`. An authority made before does not cover them, and
  is left serving the others until it is replaced
  (`AMS_TLS_REPLACE_AUTHORITY`; docs/integration.md, *Upgrading a server
  that is already running*).

- A run in the tasks' history opens onto what it did: each work a refresh
  took, in order, with how it went — refreshed, failed and why, gone
  meanwhile — and a link to its record. The run's whole summary, its start
  and end, and the instance that ran it are read there too. Written down as
  the run goes (`job_entry`), kept and pruned with the runs; a run older
  than this says so.

### Changed

- A work with no identifier elsewhere — one made by hand, that no refresh
  ever touches — shows none of its edits as locks: not on its record, its
  seasons and episodes, nor in the catalogue's list. Nothing is locked
  against nothing. The server files the edits as it did, which is what
  keeps them the day a source is given.
- *Members too*, on the access page, lets members' keys onto every relay —
  TMDB's, TheTVDB's, AniList's — rather than TMDB's alone; the setting keeps
  its key, `api.tmdbMembers`. The *Relays* cache space holds what every
  relay answered.
- This server's own calls to TheTVDB and AniList carry its mark, so a
  resolver that sends those names here is met with a `508` rather than a
  loop.

### Fixed

- A refresh asked for a work made by hand left its run open in the
  history, as if still running, until a restart closed it with the runs a
  crash abandons. It is closed at once, as the refusal it is, and says why.

## [0.5.0] — 2026-10-04

### Changed

- A series near an air date is fetched again sooner. One that has not
  started — upcoming, or with no episodes yet — every two hours in the week
  of its premiere or of its next episode, and every hour in the day of it,
  after the premiere as before it; any series still running, no later than
  an hour after its next episode airs, at the instant a provider gave or
  else at midnight UTC of its day. Every other work keeps its interval.
  *Magical Explorer*'s episodes reached TheTVDB and TMDB hours after it
  premiered, and six hours from its last refresh kept them from Sonarr for
  longer still. A refresh that fails near an air date is tried again on the
  same cadence rather than six hours later. A series takes it from its next
  refresh.
- Sonarr's request for a series with no episodes yet, or one that premieres
  within two days either side, is answered with a copy fetched there and
  then when the one held is more than an hour old. Sonarr asks again only
  every few hours, and kept the copy from before the episodes were listed.
- The work editor is a record in five tabs — *Record*, *Seasons &
  episodes*, *Artwork*, *People & titles*, *Elsewhere* — in place of one
  page of a dozen panels. The fields are grouped as a card groups them
  (identity, synopsis, broadcast or release, classification, links), can be
  narrowed to the locked or the empty ones, and are shown as what they are:
  a date as a date, a genre in its colour, an address as a link, a still as
  the picture, with the stored form beside it. The seasons stand in a rail
  beside the one chosen, each episode opening onto every field of its own;
  the artwork is a light table by kind, the seasons' own below; the
  identifiers, every rating a source gave, the related works, TheTVDB's other
  numberings and TMDB's suggestions have a tab of their own, and the
  translations held are listed beside the credits. The address carries the
  tab (`?tab=`), and the anchors the public pages link with still land on
  it. Enabling the record, unlocking everything and deleting it sit beside
  the sources rather than across the top.

### Added

- Editable, and locked like any field: a work's TheTVDB qualifier, the
  country of its rating and its TMDB collection; a season's TMDB and TheTVDB
  ids; an episode's TMDB and TheTVDB ids, and where a special belongs — after
  a season, or before an episode. The editor also offers what the API always
  took: an episode's synopsis, runtime, still and absolute number when it is
  added by hand, a season's synopsis, a credit's photograph, an alternative
  title's kind and language, and an image's language and the season it is for.

### Security

- A homepage, a theme or an episode's still locked by hand is refused unless
  it is an address a client can follow — `http` or `https`, or an upload's
  own origin — so a `javascript:` or `data:` scheme locked in by someone who
  may edit is never served as a link to a visitor or a client. The interface
  draws any other scheme as words rather than a link, wherever a field is
  linked. A YouTube trailer id is checked for its shape, and a rating's
  country for its two capital letters.

### Fixed

- A series with an episode Skyhook has no name for yet is read whole.
  Skyhook leaves `title` out for such an episode, and the whole answer was
  refused for it, so a new series lost what only Skyhook gives: *Magical
  Explorer*'s first episode reached Sonarr at midnight UTC of its Japanese
  day, nine hours after it aired, rather than at the instant Skyhook knows.
  Whatever else Skyhook leaves out, or a mirror sends as `null`, is read as
  nothing, and an entry that cannot be read is left out rather than the
  series. Sonarr is still sent `TBA` for the episode. A series shows it from
  its next refresh; Sonarr takes it at its own next refresh of the series.
- A series due a refresh that no provider answers for is served to Sonarr
  as it is held, rather than as a 404. The attempt counts as a failed
  refresh, so the requests that follow are answered at once instead of each
  waiting on the providers again.
- A series TheTVDB tells apart from a homonym reaches Sonarr under the
  title Skyhook gives it — *Rurouni Kenshin (2023)*, *The Office (US)* —
  where TMDB's name, which the title usually is, carries no such mark. A
  work TheTVDB has no entry for is given its year instead when another
  series here goes by the same title. Two series Sonarr knows by one title
  make its lookup by title fail, and the releases by that name were dropped.
  A locked title still goes as it was locked. A new column holds what
  TheTVDB adds, filled in as each series is next refreshed, and kept through
  a refresh neither TheTVDB nor Skyhook answers or a sync that asks only
  other sources; Sonarr takes the title at its own next refresh of the
  series.
- A special reaches Sonarr with its own name, synopsis and still where TMDB
  numbers specials differently from TheTVDB. TMDB's were taken by number:
  *Rurouni Kenshin*'s first special, a 1997 film on TheTVDB, carried the
  still and TMDB id of TMDB's first, the series' last episode, and, on a
  server set to another language than Sonarr's, that episode's name.
  Another provider's special now fills one of TheTVDB's only when both date
  it the same day: the only special either has that day, or one of several
  that both sides number alike. One without a date fills nothing, and the
  regular seasons are matched by number as before. An episode TMDB has no
  text for in the language asked is now asked of TheTVDB even when
  everything TMDB sent was complete: that last episode, which TheTVDB counts
  in season 3, reached an English Sonarr in French. A series shows it from
  its next refresh; Sonarr takes it at its own next refresh of the series.
- An episode TMDB has no name for reaches Sonarr as `TBA`, as Skyhook sends
  it. TMDB calls such an episode by its number in the language asked —
  `Épisode 3`, `Folge 3`, `第3話` — and that went to Sonarr as its title:
  Sonarr named files after it, and its check that an episode is named
  before it is imported let it through. *Reincarnated as a Sword*'s second
  season reached a Sonarr from a server set to French as `Épisode 3` to
  `Épisode 12`. TMDB's stand-in, in any of the forms its languages give it
  and with the episode's own number, is now no name, in the catalogue as in
  the text fetched for another language; another provider's title takes its
  place where there is one. A series shows it from its next refresh; Sonarr
  takes it at its own next refresh of the series.
- Sonarr's `mal:` and `anilist:` lookups, which its MyAnimeList and AniList
  import lists search by, find a series only TMDB lists while it is due a
  refresh. The lookup went through the series' TheTVDB id, which such a
  series has none of, and the anime identifier list seldom files a new one:
  the series was not found, and the import list passed it over. It is now
  looked up by the id Sonarr keeps it under, fetched again, and served as
  held when no provider answers.
- A refresh asked for by hand that no provider answers is recorded as such.
  When the providers came back with nothing, the series was looked up as
  Sonarr looks it up, and the copy held — current, or kept for want of an
  answer — was taken for a fresh one: the run read "refreshed from a
  provider" with every provider out of reach.
- A work switched off in the catalogue is served to Sonarr and Radarr from
  the store, as it is held, and no provider is asked for it on their
  requests. It was taken for one the store did not hold: each request for
  it fetched it again from every provider and was answered with the copy
  written all the same — or with a 404 when no provider answered, on which
  Sonarr takes a series for deleted, as a Fan-Kai switched off while the
  Fankai source is off always was. The sweep still passes such a work by,
  and a refresh asked for by hand still fetches it.
- A film due a refresh that no provider answers for is served to Radarr as
  it is held, as a series is to Sonarr. Radarr was answered with a 404 by
  its TMDB id, with nothing by its IMDb id — or an error, when TMDB could
  not be reached — and its bulk request left the film out. The attempt
  counts as a failed refresh, so the requests that follow are answered at
  once instead of each waiting on the providers again.
- Sonarr's request for a series switched off in the catalogue, in a
  language its episodes' text was never fetched in, asks no provider
  either: it is served what is held in that language. That text was still
  fetched from TMDB and TheTVDB, once for each new language asked for.
- The dialog that disables a work says what that does now: the work is
  hidden from the site, the catalogue and the native API, and Sonarr and
  Radarr keep getting the copy held here, which is no longer refreshed on
  its own. It said the work stopped being served to every client, as the
  administration's catalogue said of the works it lists.
- A series' episode text in a language survives a request in that language
  that no provider answers. A series asked for in a language for the first
  time since its last refresh has its episodes' text in it fetched again,
  and the text held was deleted before the answer was written: with TMDB
  and TheTVDB out of reach nothing was written back, the language was
  marked fetched all the same, and Sonarr was given the episodes in the
  server's own language until the series' next refresh. An episode's text
  is now replaced only by what a provider gives for it, and the language's
  text as a whole only by an answer from every provider asked. A fetch that
  comes to less — a season TMDB did not answer for, TheTVDB out of reach,
  or nothing at all, as for a language neither has — is tried again when a
  failed refresh would be, six hours later or sooner near an air date,
  rather than at the series' next refresh; the requests in between are
  served what is held without waiting on the providers. A new column holds
  when.

## [0.4.0] — 2026-09-29

### Added

- Sonarr's alternate titles, from this catalogue. Sonarr never reads the
  alternative titles of a Skyhook answer: it recognises releases only by a
  series' own title and the lists it downloads from `services.sonarr.tv` and
  TheXEM. With `services.sonarr.tv` resolved to this server and
  `sonarr.sceneMappings` on (`AMS_SONARR_SCENE_MAPPINGS`, off by default), the
  real list reaches Sonarr with a mapping added for each title of this
  catalogue in the language of the answers, in English or romanised from the
  work's own language, written in the Latin alphabet, that Sonarr does not
  know yet and that no other series answers to — so a release named in French
  or in romaji is recognised. Only the series' title in the language of the answers is also
  searched with (`sonarr.sceneMappingSearch`); the others serve to recognise
  releases. Everything else Sonarr asks of that host is relayed as it is, and
  when the real list cannot be had Sonarr keeps the one it holds.
- `AMS_TLS_REPLACE_AUTHORITY`: set to the authority's fingerprint, it replaces
  the authority once with one made for every name, the old one kept aside, in
  the files as in the database. It is how a server set up before
  `services.sonarr.tv` covers it; every client then trusts the new authority.
  See "Upgrading a server that is already running" in `docs/integration.md`.

### Fixed

- An episode nobody has named yet reaches Sonarr as `TBA`, as Skyhook sends
  it. An empty title made Sonarr list the episode as a row with nothing in it
  to click; Sonarr rewrites the titles it holds at its next refresh.
- A series whose first episode is still to come reaches Sonarr as upcoming,
  as on Skyhook, where TMDB's "In Production" had it continuing. A work shows
  it from its next refresh.

## [0.3.2] — 2026-09-29

### Fixed

- Radarr's interactive search failed for a film once its metadata came from
  this server ("Object reference not set to an instance of an object"). A
  translation with a synopsis but no title of its own was sent without one,
  which Radarr's release matching does not survive. Every translation now
  carries a title: its own, or else the film's original title, as Radarr's
  own metadata service does. Radarr rewrites the translations it holds when
  it next refreshes the film.
- A film whose original language is not known is sent as undetermined
  (`und`) rather than with none, which Radarr does not survive either: it
  could not refresh the film, and a search that found it failed whole.
- A series' first and last air dates, and an episode's air date, reach
  Sonarr as plain days. A date field here also takes a date-time, and Sonarr
  reads these three strictly as year-month-day: a date-time failed the
  series' refresh, and a search that found it failed whole; on an episode,
  it broke the search of a daily series. A date-time is sent as the day it
  names in its own zone.

## [0.3.1] — 2026-09-28

### Fixed

- The adult flag said it was kept from an earlier answer, whatever the
  sources said: it was left out of the record of where each value comes
  from. It is traced again, so the editor names the source that says a work
  is adult; a flag left off is the default and names none. A work shows its
  source from its next refresh.
- The slug no longer claims to be kept from a source: it is made here, from
  the title and the year.

## [0.3.0] — 2026-09-28

### Added

- A poster and a background can be chosen as the ones a work leads with —
  the star beside each image in the editor's artwork; none is chosen by
  default. A choice is a lock: kept through every refresh, carried with the
  locks, written in the journal. Sonarr and Radarr are given it, this site
  shows it, and the TMDB relay names it to Jellyseerr when it is one of
  TMDB's own images. A chosen image its source stops listing is kept for the
  choice.

### Changed

- Sonarr and Radarr are given one image a kind, as Skyhook and Radarr's own
  service give them: both write every image of a kind to one file, so the
  last one they were sent was the one they showed. Without a choice, an
  image added by hand leads, then the best the sources offered.

### Fixed

- Marking a work adult by hand failed on PostgreSQL: the flag was written as
  a boolean where the column holds an integer.
- A work's own AniList or MyAnimeList identifier now reaches those sources:
  the sources panel offers them, and a sync or a refresh asks them — the
  entry locked by hand first, then the identifier list's, then the one the
  work goes by. They were reached only through TheTVDB for a series, TMDB
  for a film, so a series TheTVDB does not know could not be asked at all.
- The same for TVmaze: a work's own TVmaze identifier is enough to ask it,
  where TheTVDB's was required.
- A page's preview picture follows the poster Sonarr is given: the chosen
  one, else one added by hand, else the best the sources offered.

## [0.2.0] — 2026-09-28

### Added

- A work's identity can be set by hand and locked like any other field:
  whether it is adult, its address (slug), and the identifiers it goes by
  elsewhere — edited from the work's page, written to the row as well as
  locked so the lists, the addresses and the clients' lookups follow, kept
  through every refresh, and refused when another work already goes by the
  same address or identifier.

### Changed

- A manual entry has no sources: its page no longer offers a refresh, a
  sync from sources or TMDB's suggestions, and the server refuses to
  refresh or sync one — the schedules never took them.

## [0.1.1] — 2026-09-28

### Changed

- The image is built on Debian 13 (trixie) — the Node and Rust build
  stages and the distroless runtime alike — and HAProxy 3.2 fronts the
  clients' door in `compose.multi.yaml`.
- Every dependency is at its newest: the Rust crates within their ranges,
  the frontend's `react-router` 8.4 and `@tanstack/react-query` 5.103, the
  workflows' actions at their latest releases, pinned by commit.

## [0.1.0] — 2026-09-28

The first public release: everything the server does today, as it went
public. Its image is `ghcr.io/dim145/arr-metadata-server:0.1.0`, for amd64
and arm64.

### The server

- Answers Sonarr as Skyhook (`/v1/tvdb/*`), Radarr as its metadata service
  (`/v1/movie/*`, `/v1/search`, `/v1/list/*`) and TMDB clients such as
  Jellyseerr as TMDB itself (`/3/*`, `/4/list/*`), relaying with its own
  credentials and patching every answer with the local edits — and offers
  its own API (`/api/v1/*`), documented from the handlers themselves at
  `/api/docs`.
- Keeps a canonical copy of every series and film it serves, merged from
  several sources — TMDB, TheTVDB, Skyhook, Radarr's service, Fanart.tv,
  and optionally TVmaze, AniList, MyAnimeList, IMDb's datasets and the
  Fan-Kai productions — with a provider priority, a record of where every
  value came from, and a refresh on a schedule that never touches a value
  set by hand.
- Serves the catalogue in the language a client asks for, translations
  included; exports `.nfo` documents and their artwork; carries the manual
  edits as a file between catalogues; runs on SQLite or PostgreSQL, and
  moves between them with `transfer`.
- Keeps the media works point at — pictures, cast photographs, themes — on
  disk or in an S3 bucket, with thumbnails, so the catalogue reads without
  its providers.

### The interface

- A catalogue anyone allowed may browse: works, seasons, episodes and
  people each with a page, filters, a search as the title is typed, a
  calendar of what airs, feeds, curated lists served to Sonarr and Radarr,
  where a work can be watched, what goes with it, the other orders a series
  comes in; installable, and reachable from the keyboard.
- An administration: an editor that locks what is set by hand, a sources
  matrix, a settings page in scopes, the tasks and their history, the audit
  trail, the network rules and who knocked, the media kept, the cache, and
  a dashboard with the server's health and figures.
- In English and French.

### Accounts and access

- Accounts with roles — administrator, editor, member — with API keys of
  their own, sessions, invitations, sign-ups by invitation, approval or an
  open door, and sign-in through an OpenID Connect provider with a role
  mapping.
- Each API surface switched and guarded on its own: by key, by network
  rule, or open; a public site if the administrators say so; rate limits
  and sign-up limits; a journal of every change, with who made it.

### The clients' door

- A second listener, in TLS, on the names Sonarr, Radarr and the TMDB
  clients have compiled in, with a certificate the server issues itself
  from an authority it makes on first start — constrained to those names,
  renewed before it runs out, served for the clients to trust at `/ca.crt`
  with a script at `/trust-ca.sh` — so no reverse proxy is needed in front
  of them. The operator's own certificate works instead.

### Caching, and several instances

- Two tiers of cache — the process's memory and, when configured, a Valkey
  or Redis server shared between instances and kept across restarts — with
  a page to read them back, switch each space and flush; public pages carry
  `Cache-Control` for a proxy in front; a search index on both engines;
  Prometheus metrics with a Grafana dashboard to import.
- `AMS_MODE=multi` runs several instances as one over PostgreSQL, a bucket
  and the cache server: a leader chosen by lease runs the schedules, the
  media are fetched by whichever instance is idle, what one instance
  changes the others are told, the counters and the limits are shared, and
  the clients' authority lives in the database so every door serves one
  certificate. `AMS_MODE=single`, the default, is as simple as it was.

### Running it

- A distroless container image, non-root, read-only, with its own health
  check; compose files for SQLite, PostgreSQL, a whole stack with Sonarr,
  Radarr and Jellyseerr redirected to it, and several instances behind
  Caddy and a TCP door.
- End-to-end checks against a real Sonarr, against two instances, and a
  Playwright suite over the whole interface.

[Unreleased]: https://github.com/Dim145/arr-metadata-server/compare/v0.19.0...HEAD
[0.19.0]: https://github.com/Dim145/arr-metadata-server/compare/v0.18.0...v0.19.0
[0.18.0]: https://github.com/Dim145/arr-metadata-server/compare/v0.17.0...v0.18.0
[0.17.0]: https://github.com/Dim145/arr-metadata-server/compare/v0.16.0...v0.17.0
[0.16.0]: https://github.com/Dim145/arr-metadata-server/compare/v0.15.4...v0.16.0
[0.15.4]: https://github.com/Dim145/arr-metadata-server/compare/v0.15.3...v0.15.4
[0.15.3]: https://github.com/Dim145/arr-metadata-server/compare/v0.15.2...v0.15.3
[0.15.2]: https://github.com/Dim145/arr-metadata-server/compare/v0.15.1...v0.15.2
[0.15.1]: https://github.com/Dim145/arr-metadata-server/compare/v0.15.0...v0.15.1
[0.15.0]: https://github.com/Dim145/arr-metadata-server/compare/v0.14.0...v0.15.0
[0.14.0]: https://github.com/Dim145/arr-metadata-server/compare/v0.13.0...v0.14.0
[0.13.0]: https://github.com/Dim145/arr-metadata-server/compare/v0.12.0...v0.13.0
[0.12.0]: https://github.com/Dim145/arr-metadata-server/compare/v0.11.1...v0.12.0
[0.11.1]: https://github.com/Dim145/arr-metadata-server/compare/v0.11.0...v0.11.1
[0.11.0]: https://github.com/Dim145/arr-metadata-server/compare/v0.10.0...v0.11.0
[0.10.0]: https://github.com/Dim145/arr-metadata-server/compare/v0.8.3...v0.10.0
[0.8.3]: https://github.com/Dim145/arr-metadata-server/compare/v0.8.2...v0.8.3
[0.8.2]: https://github.com/Dim145/arr-metadata-server/compare/v0.8.1...v0.8.2
[0.8.1]: https://github.com/Dim145/arr-metadata-server/compare/v0.8.0...v0.8.1
[0.8.0]: https://github.com/Dim145/arr-metadata-server/compare/v0.7.0...v0.8.0
[0.7.0]: https://github.com/Dim145/arr-metadata-server/compare/v0.6.0...v0.7.0
[0.6.0]: https://github.com/Dim145/arr-metadata-server/compare/v0.5.0...v0.6.0
[0.5.0]: https://github.com/Dim145/arr-metadata-server/compare/v0.4.0...v0.5.0
[0.4.0]: https://github.com/Dim145/arr-metadata-server/compare/v0.3.2...v0.4.0
[0.3.2]: https://github.com/Dim145/arr-metadata-server/compare/v0.3.1...v0.3.2
[0.3.1]: https://github.com/Dim145/arr-metadata-server/compare/v0.3.0...v0.3.1
[0.3.0]: https://github.com/Dim145/arr-metadata-server/compare/v0.2.0...v0.3.0
[0.2.0]: https://github.com/Dim145/arr-metadata-server/compare/v0.1.1...v0.2.0
[0.1.1]: https://github.com/Dim145/arr-metadata-server/compare/v0.1.0...v0.1.1
[0.1.0]: https://github.com/Dim145/arr-metadata-server/releases/tag/v0.1.0
