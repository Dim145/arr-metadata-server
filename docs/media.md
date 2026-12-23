# Keeping the media

Every picture and theme a work points at can be fetched once and kept, so
the catalogue reads without its providers — and keeps reading when they are
gone. Set `AMS_MEDIA_STORAGE` to `filesystem` (files under `AMS_MEDIA_DIR`,
`data/media` by default) or `s3` (a bucket, Amazon's or anything that speaks
S3 — Garage, MinIO, RustFS, Ceph — with `AMS_S3_ENDPOINT`, `AMS_S3_REGION`,
`AMS_S3_BUCKET`, `AMS_S3_ACCESS_KEY` and `AMS_S3_SECRET_KEY`). Off by
default: nothing is kept until it is asked for.

- **What is kept.** The work's posters, backdrops, banners and logos, its
  seasons', its episodes' stills, its cast's photographs, its characters'
  pictures and their voices' portraits, the logos of the networks and
  companies credited on it, and the theme music of a Fan-Kai, of an anime, or
  of a series from Plex's theme library; the poster and
  background of each TMDB collection kept. Never a trailer or a video. The
  cast's photographs — the characters' and the voices' with them — and the
  themes are each a switch on **Administration › Media**, where the store's
  figures, the failures and the tasks are.
- **When.** As a work is stored — a refresh, a sync, an import — its media
  go in line, and a worker fetches them a few at a time; the work is served
  the moment its details are, and its pictures switch to the copies kept as
  they land. **Store everything** fetches what a catalogue held before the
  store was switched on. An address that fails is tried again a few hours
  later, five times; one that answers with something else is given up on at
  once. Both are listed on the page, to be tried again.
- **Where from.** An address is whatever somebody who may edit put on a work,
  so none is fetched from this machine, from a cloud's metadata service or
  from any other address only this server can reach — however it is written,
  and whatever it redirects to. A picture mirror on a private network is
  reached all the same; `AMS_MEDIA_PRIVATE_NETWORKS=false` keeps the store
  and the NFO export out of `10/8`, `172.16/12`, `192.168/16`, `100.64/10`
  and IPv6's unique-local `fc00::/7` too (`true` by default). A writer who is
  not an administrator is told of a picture that failed only that it "could
  not be fetched", and not how many tries it took: what the address answered,
  or that it did not, is the administrator's to read on **Administration ›
  Media** — an address is whatever a writer typed in, and what came back for
  each would be a map of the network the server is on.
- **How they are served.** Every copy is addressed by the hash of its bytes
  under `/media/`, and served immutable. The rows keep the providers'
  addresses: a work is rewritten as it is read, never as it is written, and
  asking for a copy to be forgotten puts the provider's address back.
  Sonarr, Radarr, Plex, Kodi, Jellyfin and the NFO documents are given the
  pictures as they were fetched — JPEG and PNG, whole — at the copies'
  addresses when `AMS_PUBLIC_URL` is set, and at the providers' when it is
  not, since only this server's own pages can follow a path. TMDB's own
  clients can be sent here too: with `tmdb.images = server`, the TMDB relay's
  configuration names `/tmdb-images/{size}/{file}` as TMDB's image server,
  which serves a picture kept here from the store, whatever the size asked,
  and hands any other on from TMDB — see
  [The relays](relays.md#tmdbs-pictures-from-this-server). This server's
  own pages are given the same pictures, or smaller copies once those are
  turned on: see below. A bucket's media go through this server, or, with
  **Sent to the bucket's own address**, a reader is redirected to a
  presigned address good for an hour.
- **By hand.** From a work's page, a picture or a theme can be uploaded —
  read for what it is, never for what it is called; SVG is refused, since a
  document that can carry a script must not be served from here — and a
  copy taken away. An upload's file goes with it; a provider's copy is
  fetched again at the next refresh. A picture may weigh 25 MiB and a theme
  60, a writer who is not an administrator keeps 1 GiB of uploads all told,
  and an upload is cut off at the weight of what it is as it is read —
  told by its first bytes, or by the `kind` of the form when that comes
  before the file —, not once all of it is held in memory; one whose first
  bytes are neither a picture nor a sound is refused with them.
- **The sweep.** Daily, and on request: what no work points at any more —
  a work removed, a picture a provider dropped, an upload taken off — is
  forgotten and its file deleted, and a file no row names is removed once it
  has had its hour.
- **By work.** The Media page ranks the works by what their media come to —
  the heaviest first, the most kept, or the most given up on, by the switch
  above the table or its column heads — each with how many it keeps, how many
  wait or were given up on, and what those kept weigh with their copies; a
  picture two works share counts for each, as each one's media list shows it —
  but a company's logo or a collection's picture given up on is no work's
  failure: the page counts it once, among the media given up on.
  Enter on a row opens the work in the editor. The dashboard names the three
  heaviest. Through the
  API: `GET /api/v1/media/works?sort=space` (or `count`, `failed`), and a
  work's own `totals` in `GET /api/v1/items/{id}/media`.
- **Moving the store.** The rows say which copies exist, not where: pointed
  at another bucket or directory, they name files that are not there.
  Either copy the files across first, or **Forget every copy** on the Media
  page and store everything again. A database transfer carries the rows,
  not the files.

## The copies the pages are given

A poster kept is two to three thousand pixels tall and a background up to
four thousand wide: what a client that keeps one picture wants, and ten
times what a card or a page draws. So this server can give its own pages
WebP copies instead, made of each picture at the widths it is drawn at,
once and twice over for a dense screen, never wider than the picture and
never wider than 1920 pixels:

| A picture drawn as | Widths |
|---|---|
| a poster, a season's poster, key art | 240, 480, 960 |
| a background | 640, 1280, 1920 |
| a landscape, a banner | 500, 1000 |
| a logo | 400, 800 |
| an episode's still | 320, 640 |
| a photograph of the cast | 120, 240 |

They are off until somebody turns them on — **WebP copies for the pages**
on the Media page, the setting `media.webp` — and until then the pages are
given the pictures themselves, whole, with the AVIF copies over them where
the night made some (see [AVIF](#avif)): no WebP copy is made. A page
learns which with the site's other options (`webp` in
`GET /api/v1/auth/options`) — the catalogue's pages before they draw
anything — and asks for the right files from its first picture.

- **WebP.** Lossy, at quality 80, through libwebp's encoder — a poster's
  colours converted with its sharper method, so that thin lettering keeps
  its edges, and a transparency kept exact beside the colours; lossless
  for drawn art, a logo, clear art, character art or a disc, whose edges
  are its transparency and whose flat colours a lossless copy keeps in
  fewer bytes; a photograph transparent somewhere, a poster with rounded
  corners, weighed seven times as much that way. On fifty posters from
  TMDB, a 480-pixel WebP weighs 53 KB on average and takes 24 ms to write,
  against 83 KB for the JPEG thumbnail earlier versions made and 699 KB for
  the original.
- **Made once, when first asked for.** A copy is named by its picture's
  hash and its width — `/media/<hash>-480.webp` — and kept beside the
  picture in the store, in a directory of its own. While the copies are
  on, the copy a page asks for first is made as the picture is stored: a
  poster's 480, a background's 1280. Any other is made the first time a
  page asks for it — a few hundred milliseconds for a large background —
  and served from the store after. A width no page asks for is refused, so
  a picture has a dozen copies at the most, a picture's own width being one
  only where it is no wider than 1920. The thumbnails earlier versions
  made are still served; none is made any more. Making one is work, and is
  held to what the rest of the server's is: the address that asks is counted
  against `AMS_RATE_LIMIT_PER_MINUTE` each time it asks for a copy that is not
  kept yet — a copy already kept is served, and a picture, for nothing —; at
  most thirty-two are made at once, and a page that asks for one when there
  is no room is sent the picture itself, for that time, and asks again; and
  a copy waits for its turn among the pictures being decoded before its
  picture is read from the store, not after.
- **Turned on.** The pages ask for the copies at once, and the pictures
  kept already have theirs made as they are asked for: a catalogue's first
  pages after the switch are a little slower to fill.
- **Turned off.** The pages are given the pictures themselves again, and
  no copy is made. A page opened before, which still asks for one, is
  given the copy where it is kept, and sent to the picture where it is not,
  for that time only. The copies made stay in the store, ready should they
  be turned back on, until they are deleted: see
  [Deleting the copies of a format](#deleting-the-copies-of-a-format).
- **Read safely.** A picture is decoded in Rust, never by libwebp: a
  picture past 16,384 pixels a side or 100 million pixels is not decoded
  at all, nor one whose decoding would hold more than 256 MB at its worst,
  and a decoder that panics on what it is given is a copy refused, not a
  server brought down. Such a picture is served whole. What decoding holds
  is counted from the picture's header, before a byte of it is decoded, by
  the byte a pixel at the worst moment of the way from the file to the copy:
  the decoder's buffer and what it keeps beside it — a progressive JPEG's
  coefficients, six bytes a pixel more than its three —, the copy a quarter
  turn makes, the copy that makes the pixels eight bits an RGB or RGBA
  channel, what the resizer holds beside them, and what is held at the end:
  3 to 9 bytes a pixel for a picture in colour, 16 for one with transparency.
  A grey picture of 10,000 by 10,000 pixels is 100 MB for its decoder, and
  took some 700 with the copies made of it; it is counted at 400 MB, or 900
  where a copy is made of it, and refused. The pictures being decoded hold
  256 MB between them, whatever their sizes: a large one waits for those
  before it, and small ones go side by side. What an encoder holds to write
  a copy is its own matter, and a copy is never wider than 1920 pixels.
- **The square for Plex.** A background kept is also cut into a square
  from its middle, 1080 pixels a side, as a JPEG — Plex's
  `backgroundSquare`: see [Plex](plex.md#what-is-served).

### What a page draws before the picture is there

As a picture is stored, the colour most of it is and a
[ThumbHash](https://evanw.github.io/thumbhash/) of it — a blurred sketch in
two dozen bytes, its proportions and its transparency included — are worked
out and kept with it. The native API gives both, with the picture's size,
for the pictures a card or a page leads with (`pictures`, beside a work's
`images`); the interface paints the colour behind the frame at once and the
sketch under the picture until it arrives, and gives the picture's box its
proportions before a byte of it is there.

### Preparing what was kept before

Pictures stored before this version have no placeholder, and no first
copy: a page draws them without one, and — while the WebP copies are on —
has their copies made as it asks for them. The task **Prepare the
pictures** (`media.variants`, on **Tasks** and on the Media page, which
says how many are left) works out their placeholders and, while the WebP
copies are on, makes their first copies, a few at a time. It runs only
when somebody runs it — never at start: a catalogue's pictures are hours of
decoding on a small machine. It can be stopped; each picture is noted as it
is done, so the next run takes up where the last one stopped.

### AVIF

AVIF is a third lighter than WebP, and seconds to make. With **AVIF copies
at night** on (the setting `media.avif`, off until it is set), the task
`media.avif` makes, each night at three — or when [its schedule](interface.md#when-it-runs)
says — an AVIF copy of every poster
at 480 and 960 pixels and of every background at 1280 and 1920, one after
another on one core; it can also be run by hand, and stopped. A page offers
the AVIF copies, through a `<picture>`, only where they exist and reach as
wide as the WebP ones they stand for: a browser looks at the one source it
picks, and a narrower copy would draw a dense screen's picture soft. A
background's 1920 takes about a second and a half at night. No browser is asked
what it reads: the addresses are fixed, and every browser the interface
supports reads both.

With the WebP copies off, a page offers the same AVIF copies over the
picture itself, by the same rule: where they reach as wide as the role the
picture is drawn in, a browser takes the AVIF of the width it needs rather
than the whole picture, and where they do not, the picture. An AVIF whose
file has gone is answered with the WebP of its width while those are on,
and with the picture while they are off.

Measured on fifty posters from TMDB, on one core of an Apple M-series
processor, at quality 68 and rav1e's speed 6:

| | 480 wide | 960 wide |
|---|---|---|
| AVIF, rav1e's assembly | 316 ms, 37.7 KB | 1,044 ms, 104 KB |
| AVIF, Rust alone | 732 ms, 37.7 KB | 2,439 ms, 104 KB |
| WebP, quality 80 | 24 ms, 53.9 KB | 110 ms, 160 KB |

The container image is built with rav1e's assembly (the `avif-asm`
feature; NASM assembles it on x86_64); a build from source has it with
`cargo build --release --features avif-asm`. Making them takes about 170 MB
of memory at its peak.

### Deleting the copies of a format

Turning the WebP or the AVIF copies off on the Media page while some are
kept asks what becomes of them, and says how many there are and what they
weigh. **Cancel** changes nothing. **Turn off and keep them** turns them
off and keeps the copies: a WebP copy is ready should they be turned back
on, and an AVIF copy is still given to the pages, though no other is made.
**Turn off and delete them** turns them off and deletes every copy of that
format, to have the space back. With none kept, the switch simply turns
off.

The deletion runs in the background, a few hundred copies at a time — each
file taken from the store, then its row — and the Media page says
**Deleting copies now** until it is over. Turned on again meanwhile, the
setting stops it where it is. The pictures themselves are never touched,
nor the squares Plex is given.

Through the API, an administrator's: `DELETE /api/v1/media/variants/webp`
(or `avif`), once that format's setting is off. It answers at once, `202`,
with how many copies there were and what they weighed (`copies`, `bytes`),
and the store's status says `purging` while it runs
(`GET /api/v1/media/status`). It is refused with `409` while the setting
is still on, while the AVIF copies are being made, or while another
deletion runs, and with `503` when no store is configured. Of several
instances, the one asked may not have heard yet that the setting is off:
the Media page asks once more a second later.

The providers' terms still apply to what is kept: TMDB, TheTVDB and
Fanart.tv each say what may be done with their pictures.

The switches of the **Media** page — store, how a bucket's copies are served, the cast's
photographs, the themes, the WebP copies, the AVIF copies — are settings: see
[Media](settings.md#media) in the settings reference.
