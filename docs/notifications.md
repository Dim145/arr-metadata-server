# Notifications

*Administration › System › Notifications* (`/admin/notifications`, an
administrator's page) is where the server tells somebody what happens: a work
imported or deleted, a series that gained a season or ended, an air date that
moved, a refresh that started failing, a picture given up on, a newer version
out, any action of the audit trail. Each **destination** is an
address, the way it is posted to, and the events ticked for it, with a test and a
log. There can be as many as you like.

Nothing is sent from the request that did the thing. An event is written down once
for each destination that wants it, before anything is sent, and a worker of its own
sends it, tries it again when it is not taken, and keeps a log of what came of it. A
slow or failing destination costs the action nothing, and a restart loses nothing
owed.

## Kinds of destination

| Kind | Address | What is posted |
|---|---|---|
| **Standard Webhooks** (`standard`) | Your receiver's: `https://example.com/webhooks/catalogue` | `application/json`, `{"type", "timestamp", "data": {"actor", "target", "detail"}}`, signed (below). The events that say more in fields carry them in `data` too, beside those three ([what a refresh changed](#what-a-refresh-changed)) |
| **JSON, as before** (`json`) | Any address that takes JSON | The body the single webhook of earlier versions was posted: `event`, `actor`, `target`, `detail`, `at`, and a one-line `content` and `text` — and a `data` object, for the events that say more in fields. Not signed |
| **Discord** (`discord`) | A channel webhook's: `https://discord.com/api/webhooks/…` | `{"content": "<the line>", "allowed_mentions": {"parse": []}}`: the line alone, cut to fit Discord's limit, with mentions switched off, so that an `@everyone` in a title is shown and not obeyed |
| **Slack** (`slack`) | An incoming webhook's: `https://hooks.slack.com/services/…` | `{"text": "<the line>"}`, with `&`, `<` and `>` escaped as Slack asks, so that nothing in a title is read as a mention |
| **ntfy** (`ntfy`) | The topic's: `https://ntfy.sh/your-topic`, or your own server's | The message as the body, with `Title`, `Tags` and `Priority` as headers (3, or 4 for a failure or a refused sign-in), and `Authorization: Bearer …` when a token is set. A title that is not ASCII is encoded as RFC 2047 says |
| **Gotify** (`gotify`) | The server's: `https://gotify.example.com`; `/message` is added | `{"title", "message", "priority"}` (5, or 8 for a failure), with the application's token in `X-Gotify-Key`. The token is required |
| **Apprise** (`apprise`) | An Apprise API's notify address with its key: `http://apprise:8000/notify/apprise` | `{"title", "body", "type"}`, the type being `info`, `warning` (a refused sign-in) or `failure` (a failed refresh, a medium given up on). Credentials, where the API asks for them, can be written in the address |

The line a chat shows reads `Cinémathèque · item.imported · series 01a0… · by admin`:
the event, what it says, and who did it. The three events of
[what a refresh changed](#what-a-refresh-changed) are told by what they say instead
of by their name — `Cinémathèque · Frieren: season 2 added` — and ntfy, Gotify and
Apprise have that for a title.

The address must be an `http` or `https` one, at most 2000 bytes, and must not name
this machine or an address only it can reach — loopback, link-local, a cloud's
metadata service. It is checked when the destination is saved, and what its name
resolves to is checked again at every post. Addresses on your own network
(`192.168.x.x`, `10.x`, a Tailscale address) are fine: an ntfy or a Gotify beside
the server is the usual case. What lets anybody post as the server — a Gotify
application's token, an ntfy topic's token, a Discord or Slack address, which holds
its own — goes over plain `http` only to such an address, or to a name only a home
network knows (`.lan`, `.local`, `.home.arpa`, `.internal`, a name without a dot);
anywhere else it needs `https`, said when the destination is saved and again at
every post. A name is at most 100 characters; a token is at most
500 visible characters. Webhooks are posted directly, whatever `HTTP_PROXY` says.

## Events

Each destination ticks its own events:

- **Every event** (`*`), those added in later versions included.
- **What happens on its own**, facts nobody did: `item.season_added`,
  `item.status_changed` and `item.date_moved`, what a refresh changed of a work that
  a person waits for ([below](#what-a-refresh-changed)); `refresh.failed`, once, when a
  work starts failing — not at each try while it goes on, and not for a supplement
  that did not answer (TVmaze, Fanart.tv, AniList, MyAnimeList): the work is
  refreshed all the same ([grouped](#failed-refreshes-grouped) for the kinds people
  read); `media.failed`, a picture or
  a theme whose every fetch failed; `update.available`, once per version, while the
  check for a newer version (`updates.check`) is on; `numbering.fallback`, once, when
  TMDB starts numbering a series TheTVDB stopped answering for
  ([who numbers a series](sonarr-radarr.md#who-numbers-a-series)), or when the
  numbering of a series TheTVDB no longer knows is kept as it was served
  ([a series TheTVDB no longer knows](sonarr-radarr.md#a-series-thetvdb-no-longer-knows));
  `backup.completed` and `backup.failed`, each time the scheduled task, or a
  backup asked for on the Backups page, ends ([backups](install.md#backups)).
- **Any action of the audit trail**: `item.imported`, `item.created`, `item.deleted`,
  `item.refreshed`, `item.renumbered`, `override.set`, `list.updated`,
  `setting.changed`, `notification.created`… The names are on the destination's form
  and in `GET /api/v1/admin/webhooks/events`.

A new destination starts with what enters and leaves the catalogue — `item.imported`,
`item.created`, `item.deleted` and `dataset.imported` — and with what a refresh
changed: `item.season_added`, `item.status_changed` and `item.date_moved`. A
destination made before those three existed is told of them once they are ticked
for it, or if it takes every event (`*`): an upgrade ticks nothing. An event name is
lowercase letters, digits, dots and underscores; a destination names 200 at the most.

Two things are never passed on: the name typed into a failed sign-in, which was
typed by whoever came to the door with no credential, and a destination's address or
token. Changes to the destinations are in the audit trail too —
`notification.created`, `notification.updated`, `notification.deleted` — by name, never
with the address or the token, and can be told to a destination like any other
action.

## What a refresh changed

Three events say what a refresh changed of a work already in the catalogue, in the
words somebody following it would use:

| Event | When | The line |
|---|---|---|
| `item.season_added` | A refresh gives a series a season it did not have. The specials, season 0, are left out | `Frieren: season 2 added` |
| `item.status_changed` | A refresh changes the status of a series or a film | `The Bear: Continuing → Ended` |
| `item.date_moved` | A refresh changes the day an episode to come airs, or the day a film to come is out | `Dune: Part Three: in cinemas 18 Dec 2026 → 17 Dec 2027` |

They come from a refresh and from nothing else: the schedule's, one asked for on the
work's page, through the API or through the MCP server, one a client's request set
off, and a sync from chosen sources, which asks them again as a refresh does. The
server sets the work as it was served before the refresh beside the work as it is
served after, locks included. So:

- **What a lock holds is never told of.** A status or a date locked by hand is
  served the same whatever its source says beneath it.
- **An import or a work entered by hand tells none of them**: there was nothing
  before. Nor does the first refresh of a work entered by hand, which is where its
  seasons come from.
- **An edit by hand** (`override.set`), **a restore, a file of locks imported and a
  merge of two works** tell none of them either. Those are actions of the audit
  trail, with events of their own.
- **A refresh that is only previewed** writes nothing and tells nothing.
- **A refresh that hands a series' numbering** from one source to another puts
  another source's list in the place of the one held: only a change of status is
  told of it, not the seasons or the dates that differ between the two lists. That
  is a series TheTVDB stopped answering for, numbered by TMDB in its place, or
  given back ([who numbers a series](sonarr-radarr.md#who-numbers-a-series)); and a
  series TMDB numbered for want of a TheTVDB id, numbered by TheTVDB from the
  refresh after it is found one. The server reads it off the work itself — which
  source its episode list is from, before and after.
- **A refresh that fails after it wrote the work** — the work is written, a step
  that follows is not — tells what it changed all the same: the next refresh starts
  from the work as written, and would find nothing to tell.

`item.status_changed` carries the catalogue's own values — `continuing`, `ended`,
`upcoming` or `deleted` for a series; `tba`, `announced`, `inCinemas` or `released`
for a film — and the line says them as the interface does in English. A series a
source calls cancelled is `ended`. A work given a status it had not, or left without
one, has not changed its status.

`item.date_moved` is told when the day before or the day after is **today or later**,
today being the day in the schedules' time zone (`schedule.timeZone`): a day already
past, corrected to another day past, is not news. An episode that had no day and is
given one to come is told with no `before`; a day to come that is withdrawn, with no
`after`. One event is told per work and refresh, with every episode that moved: the
first twenty in `episodes`, and how many in `total`. An episode is followed by its
TheTVDB or TMDB id, so one that was only renumbered has not moved, and one the
catalogue did not hold before is new, not moved. The episodes of a season the same
refresh added are that season's news alone.

A film has up to three days of its own, not each country's: in cinemas
(`inCinemas`), its digital release (`digitalRelease`) and its physical release
(`physicalRelease`). Each is set beside itself — the day in cinemas beside the day
in cinemas, never beside the digital release — and one event carries every one that
moved. So a film known by its digital release alone that is given the day it was in
cinemas, years ago, has not moved; and the digital release of a film already in
cinemas, moved, is told.

Each is told as it is found, one message per work: nothing groups them. Among several
instances it is told once — by the instance that made the refresh, and once only if
two of them refresh the same work at the same moment.

### Their payloads

For a `standard` destination, `data` carries the three fields every event has —
`actor` is `system`, `target` the work's id, `detail` the line, and under it, for a
chat, what else is known — and the fields below. A `json` destination is given the
same fields in a `data` object. `work` is the same in all three: `id`, `kind`
(`series` or `movie`), `title`, `year` (or `null`) and `externalIds`, the ids the
catalogue holds for it. Days are `YYYY-MM-DD`.

`item.season_added` — `seasons`: each season added, with its `number`, its `name`
(or `null`), how many `episodes` are known and `firstAired`, the day its first
episode airs (or `null`):

```json
{
  "type": "item.season_added",
  "timestamp": "2026-12-22T08:00:00Z",
  "data": {
    "actor": "system",
    "target": "019b3f6e-5d0a-7c31-9a55-0d6f2f4c8e11",
    "detail": "Frieren: season 2 added\nSeason 2: 12 episodes, from 16 Jan 2027",
    "work": {
      "id": "019b3f6e-5d0a-7c31-9a55-0d6f2f4c8e11",
      "kind": "series",
      "title": "Frieren",
      "year": 2023,
      "externalIds": { "tmdb": 209867, "tvdb": 424536, "imdb": "tt22248376" }
    },
    "seasons": [
      { "number": 2, "name": "Season 2", "episodes": 12, "firstAired": "2027-01-16" }
    ]
  }
}
```

`item.status_changed` — `before` and `after`, the status it had and the one it has:

```json
{
  "type": "item.status_changed",
  "timestamp": "2026-12-22T08:00:00Z",
  "data": {
    "actor": "system",
    "target": "019b3f6e-61c2-7f08-b1d4-7a3e5c9d2b40",
    "detail": "The Bear: Continuing → Ended",
    "work": {
      "id": "019b3f6e-61c2-7f08-b1d4-7a3e5c9d2b40",
      "kind": "series",
      "title": "The Bear",
      "year": 2022,
      "externalIds": { "tmdb": 136315, "tvdb": 403245, "imdb": "tt14452776" }
    },
    "before": "continuing",
    "after": "ended"
  }
}
```

`item.date_moved`, for a series — `episodes`: each episode that moved, with its
`season` and `episode` numbers, its `title` (or `null`), and the day `before` and
`after` (either may be `null`); and `total`, how many moved:

```json
{
  "type": "item.date_moved",
  "timestamp": "2026-12-22T08:00:00Z",
  "data": {
    "actor": "system",
    "target": "019b3f6e-5d0a-7c31-9a55-0d6f2f4c8e11",
    "detail": "Frieren: 2 air dates moved\nS02E05: 13 Feb 2027 → 20 Feb 2027\nS02E06: airs 27 Feb 2027",
    "work": {
      "id": "019b3f6e-5d0a-7c31-9a55-0d6f2f4c8e11",
      "kind": "series",
      "title": "Frieren",
      "year": 2023,
      "externalIds": { "tmdb": 209867, "tvdb": 424536, "imdb": "tt22248376" }
    },
    "episodes": [
      { "season": 2, "episode": 5, "title": "A Promise", "before": "2027-02-13", "after": "2027-02-20" },
      { "season": 2, "episode": 6, "title": null, "before": null, "after": "2027-02-27" }
    ],
    "total": 2
  }
}
```

and for a film — `releases`: each of its releases that moved, with its `field`
(`inCinemas`, `digitalRelease` or `physicalRelease`, the work's own field in the
API) and the day `before` and `after` (either may be `null`):

```json
{
  "type": "item.date_moved",
  "timestamp": "2026-12-22T08:00:00Z",
  "data": {
    "actor": "system",
    "target": "019b3f6e-6a77-7b9e-8c02-4e1d9f3a6c58",
    "detail": "Dune: Part Three: in cinemas 18 Dec 2026 → 17 Dec 2027",
    "work": {
      "id": "019b3f6e-6a77-7b9e-8c02-4e1d9f3a6c58",
      "kind": "movie",
      "title": "Dune: Part Three",
      "year": 2026,
      "externalIds": { "tmdb": 1170608 }
    },
    "releases": [
      { "field": "inCinemas", "before": "2026-12-18", "after": "2027-12-17" }
    ]
  }
}
```

A single episode moved is told in one line, `Frieren S02E05: 13 Feb 2027 → 20 Feb
2027`; one given its first day, `Frieren S02E06: airs 27 Feb 2027`; a day withdrawn,
`… → no date`. A chat is shown five lines beneath the headline at the most, and
`and 7 more`. A film's line names the release — `in cinemas`, `digital release`,
`physical release` — and one first given its day says the day alone, `Untitled:
digital release 5 Mar 2027`; several moved at once are a headline, `Dune: Part
Three: 3 release dates moved`, and a line each.

## Failed refreshes, grouped

A destination with **Group failed refreshes** on is not posted a message for each work
whose refresh failed. The failures wait five minutes from the first, then go as one
`refresh.failed` message: how many, counted by cause — the source and the kind of
failure — and the first works named.

```
34 refreshes failed since 2026-10-18T02:10:04Z
TheTVDB — timed out: 31
TMDB — 404 Not Found: 3
“Breaking Bad” (series 01…), “Dark” (series 01…), …, and 26 more
```

An outage of a source is one message rather than one per work it touched; a failure
alone in its five minutes goes as it came. The message's title carries the count
(`refresh.failed × 34`), and its JSON a `count` field, without a `target`.

It is on by default for the kinds people read — Discord, Slack, ntfy, Gotify,
Apprise — and off for `standard` and `json`, read by programs that want an event per
work; the destination's form switches it, and the API takes `grouped`. What waits is
held in memory: a restart within the five minutes loses it, and each of several
instances groups its own.

## Verifying a Standard Webhooks signature

A `standard` destination's **signing secret**, `whsec_…`, is made by the server and
shown once, when the destination is saved: copy it into the receiver. It cannot be
read again. *Make a new secret* in the destination's form replaces it, and the
receiver needs the new one before the next event. At another address, a destination
is given a new secret of its own when it is saved.

Every post carries the three headers the
[specification](https://github.com/standard-webhooks/standard-webhooks/blob/main/spec/standard-webhooks.md)
defines:

- `webhook-id`: the event's id, `msg_…`. It is the same for every try and every
  replay, so a receiver can keep the ones it handled for a few minutes and drop a
  repeat.
- `webhook-timestamp`: when this try was signed, in seconds since 1970. Refuse one
  more than five minutes away from your clock.
- `webhook-signature`: `v1,` and the base64 of the HMAC-SHA256 of
  `{webhook-id}.{webhook-timestamp}.{body}`, keyed with the secret's bytes — the
  base64 after `whsec_`, decoded. Compare in constant time, over the body exactly as
  it arrived.

In Python, with nothing but the standard library:

```python
import base64, hashlib, hmac, time

def verify(secret: str, headers: dict, body: bytes) -> bool:
    msg_id = headers["webhook-id"]
    timestamp = headers["webhook-timestamp"]
    if abs(time.time() - int(timestamp)) > 300:
        return False
    key = base64.b64decode(secret.removeprefix("whsec_"))
    signed = f"{msg_id}.{timestamp}.".encode() + body
    expected = base64.b64encode(hmac.new(key, signed, hashlib.sha256).digest()).decode()
    return any(
        hmac.compare_digest(expected, signature.split(",", 1)[1])
        for signature in headers["webhook-signature"].split()
        if signature.startswith("v1,")
    )
```

The Standard Webhooks libraries do the same in one call. The signature is checked in
this server's own tests against the example of the specification's reference
library.

## Tries, and the log

A post is taken when the address answers with a success (`2xx`) within 15 seconds; it
is given 10 to be reached at all. Anything else — another status, a timeout, an address
that cannot be reached, a redirect — is tried again after **5 seconds, 5 minutes, 30
minutes, 2 hours, 5 hours, 10 hours and 10 hours**: eight tries in all, over a day and
more, and then given up on.

- A redirect (`3xx`) is a failure, not something to follow: the address has moved, and
  the log says so, as Standard Webhooks asks.
- An answer with `Retry-After` is left alone that long when it is longer than the
  pause, up to ten hours.
- **`410 Gone`** switches the destination off at once, and the page says why. Switch
  it on again once the address is fixed.
- A destination switched off, by the server or by you, is owed nothing: what waited
  for it is marked given up, and can be replayed once it is on again.
- A destination with a thousand deliveries waiting is owed no more until it catches
  up, rather than queued for without end.
- An address that does not answer at all — it times out, or no connection is made — is
  posted to once for everything due to it, and what else is due to it is put off as
  that try was, each delivery by its own schedule. A destination is posted to one
  delivery at a time, in the order they are owed, and a dead address holds up no other
  destination.

**Log**, on a destination, lists what it was told, the newest first: when, the event
and what it was about, what came of it (*Delivered*, *Waiting*, *Given up*, with the
status answered or why the address was not reached, and how long it took), the tries
made and the next one. **Replay** sends a delivered or given-up one again, under the
same `webhook-id`. The log is kept **thirty days**, and **the newest thousand** of each
destination.

**Test** posts `webhook.test` to the destination at once, whatever is ticked and even
while it is switched off, and says what came of it: the status the address answered
and how long it took or, when it was not reached, why — and, when the address refused
the post, the start of what it answered, with the destination's secrets masked. A
test is written nowhere: neither in the audit trail nor in the log.

Among several instances, any instance sends what is due, each delivery once.

## Upgrading from the single webhook

Before 0.8.0 one webhook was set on the Settings page, in `webhooks.url` and
`webhooks.events`. At the first start of 0.8.0, if an address was set and no
destination existed, it became the destination **Webhook**, of the kind *JSON, as
before*: the same address, the same events — the default ones if none were set — and
the same body. Both settings were then removed. Nothing reads them any more, and the
settings API refuses them as unknown. To have it signed, change its kind to *Standard
Webhooks* and give the receiver the secret shown.

`POST /api/v1/admin/webhooks/test` is gone too, in favour of
`POST /api/v1/admin/notifications/{id}/test`, one test for each destination.
`GET /api/v1/admin/webhooks/events` stays.

## Secrets and addresses

A destination's address is never shown whole: the API and the page show its scheme,
host and port, and mask the rest, since the token of a Discord, Slack or ntfy address
is in its path. Signing secrets and tokens are write-only. None of them is written to
the log.

A token kept for an ntfy or Gotify destination goes to no other server and no other
kind of destination unless it is given again, and a Standard Webhooks receiver at a
new address is given a signing secret of its own.

An `http://` address is accepted, for a service on your own network, and is posted
to in clear: the body, and the token of an ntfy or Gotify destination in its
header, can be read on the way. Give an `https://` address to anything the post
has to cross a network you do not trust to reach. A Standard Webhooks signature
gives nothing of its secret away, but the body it signs travels in clear all the
same.

## API

All of it for administrators, under `/api/v1`, and in the OpenAPI document:

| Route | What it does |
|---|---|
| `GET /admin/webhooks/events` | The facts — the three of [what a refresh changed](#what-a-refresh-changed) first —, the audit trail's actions, the default events and the kinds. |
| `GET /admin/notifications` | Every destination: `address` masked past the host, `secretSet`, `events`, `enabled`, `grouped`, `disabledReason`, and the counts of its log. |
| `POST /admin/notifications` | Add one: `{name, kind, address, token?, events?, enabled?, grouped?}` — `grouped` left out follows the kind. A `standard` one's `secret` is in this answer only. |
| `PATCH /admin/notifications/{id}` | Change one; each field left out stays. An empty `address` keeps it; `token` left out keeps it, empty removes it. Made `standard`, its new `secret` is in the answer. |
| `DELETE /admin/notifications/{id}` | Delete one, with its log. |
| `POST /admin/notifications/{id}/secret` | Make a standard destination's signing secret anew; shown in the answer only. |
| `POST /admin/notifications/{id}/test` | Post `webhook.test`: `{delivered, status?, error?, refused?, millis}`, where `refused` is `not_web`, `internal` or `unsent`. |
| `GET /admin/notifications/{id}/deliveries?limit=&offset=` | A page of its log, the newest first (50 by default, 200 at the most), and the total. |
| `POST /admin/notifications/{id}/deliveries/{delivery}/replay` | Tell a delivered or given-up one again; refused with `409` while the destination is off or the delivery still waits. |
