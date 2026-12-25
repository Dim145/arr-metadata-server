/**
 * Reading a work the way a catalogue page needs it.
 *
 * The canonical model carries everything every provider said; a page wants one
 * poster, one backdrop, the best score and a runtime that reads as a duration.
 * Choosing among them is a judgement, so it lives here rather than being made
 * three different ways in three components.
 */

import { useSyncExternalStore } from 'react'

import * as fmt from './format'
import type { Credit, Episode, Image, MediaItem, Rating, Video } from './types'

/**
 * What the server says of a picture it keeps, beside its address: its own
 * size, the colour and the sketch it is drawn as while it loads, and the
 * widths at which an AVIF copy exists.
 */
export type Picture = NonNullable<MediaItem['pictures']>[string]

/**
 * What an image is on the page, which decides how big a file it needs.
 *
 * `card` is a poster in a grid, `poster` the one on a work's own page,
 * `backdrop` the wide strip behind a header, `headshot` a cast member and
 * `still` an episode; `frame` an episode's still drawn wide on its own page,
 * `portrait` a person's photograph on theirs, and `full` whatever the provider
 * has, for the lightbox.
 */
export type ImageRole =
  | 'card'
  | 'thumb'
  | 'logo'
  | 'poster'
  | 'backdrop'
  | 'headshot'
  | 'still'
  | 'frame'
  | 'portrait'
  | 'full'

/**
 * TMDB's own size ladder for each role, in the widths it actually serves.
 *
 * Every stored TMDB URL points at `original` — two to three thousand pixels and
 * over half a megabyte for a poster shown a hundred and ninety wide. A front
 * page of twenty-four posters was tens of megabytes. These are the published
 * sizes (`w342` of the same poster is 48 KB); the browser picks among them by
 * layout width and screen density through `srcSet`.
 */
const TMDB_LADDER: Record<ImageRole, readonly number[]> = {
  card: [185, 342, 500],
  // A poster beside a card's text, a hundred pixels or so.
  thumb: [92, 154, 185, 342],
  // A clear logo laid over the front page's backdrop.
  logo: [300, 500],
  poster: [342, 500, 780],
  backdrop: [780, 1280],
  headshot: [185],
  still: [300],
  // TMDB cuts stills at 92, 185 and 300 and nothing between that and the
  // original, so a wide still is the original past the first step.
  frame: [300],
  portrait: [185],
  full: [],
}

/**
 * The step past the ladder, where TMDB has one: the original for a still,
 * `h632` for a photograph. Widths are what the step is at least.
 */
const TMDB_BEYOND: Partial<Record<ImageRole, { size: string; width: number }>> = {
  frame: { size: 'original', width: 1920 },
  portrait: { size: 'h632', width: 421 },
}

/** The layout width each role is drawn at, for `sizes`. */
const SIZES: Record<ImageRole, string> = {
  card: '(min-width: 1280px) 200px, (min-width: 768px) 22vw, 45vw',
  thumb: '(min-width: 640px) 112px, 88px',
  logo: '(min-width: 1024px) 416px, (min-width: 640px) 336px, 240px',
  poster: '(min-width: 1024px) 192px, 160px',
  backdrop: '100vw',
  headshot: '56px',
  still: '240px',
  frame: '(min-width: 1024px) 880px, 100vw',
  portrait: '(min-width: 640px) 224px, 160px',
  full: '100vw',
}

const TMDB = /^(https:\/\/image\.tmdb\.org\/t\/p\/)original(\/[^?#]+\.(?:jpe?g|png|webp))$/i
/** A copy this server keeps: its hash, under which its own copies are made. */
const KEPT = /^(.*\/media\/)([0-9a-f]{64})\.(?:jpe?g|png|webp|gif|avif)$/i

/**
 * The widths the server makes its copies of a picture at, by role, once and
 * twice over for a dense screen — `src/media/variants.rs` makes these and
 * no others, never wider than the picture itself. None past 1920: the
 * interface is never sent a picture wider, whatever the original.
 */
const POSTER_WIDTHS = [240, 480, 960] as const
const BACKDROP_WIDTHS = [640, 1280, 1920] as const
const KEPT_LADDER: Record<ImageRole, readonly number[]> = {
  card: POSTER_WIDTHS,
  thumb: [240, 480],
  logo: [400, 800],
  poster: POSTER_WIDTHS,
  backdrop: BACKDROP_WIDTHS,
  headshot: [120, 240],
  still: [320, 640],
  // An episode's still drawn the width of the page.
  frame: BACKDROP_WIDTHS,
  // A person's photograph on their own page, as wide as a poster there.
  portrait: [240, 480],
  full: BACKDROP_WIDTHS,
}
const TVDB = /^(https:\/\/artworks\.thetvdb\.com\/banners\/.+?)(\.(?:jpe?g|png))$/i

/** The attributes an `<img>` needs to fetch no more than it will show. */
export interface Sourced {
  src: string
  srcSet?: string
  sizes?: string
  /** The AVIF copies, for a `<picture>`'s `<source>`, where they exist. */
  avif?: string
  /** The size the `src` is drawn at, where it is known: its proportions, for the box. */
  width?: number
  height?: number
  /** The full-size original, to fall back on if a copy is missing. */
  original: string
}

/**
 * The widths of a kept picture's copies a role is offered: the role's
 * ladder, never past the picture's own width — which is offered itself
 * where the ladder would go past it. Without its width, the whole ladder:
 * the server makes a width past a picture's own at its own.
 */
function keptWidths(role: ImageRole, own: number | undefined): number[] {
  const ladder = KEPT_LADDER[role]
  if (!own) return [...ladder]
  const under = ladder.filter((width) => width < own)
  return own <= ladder[ladder.length - 1]! ? [...under, own] : under
}

/**
 * What the server said of the pictures it keeps, by address: learnt from
 * every work a page reads (see `learn`) and asked by the picture drawn, so
 * that a page that has only an address — a card's, a plate's — draws it
 * with its proportions and its placeholder, and offers its AVIF copies.
 * The oldest are forgotten past a few thousand.
 */
const LOOKS = new Map<string, Picture>()
const LEARNT = new WeakSet<object>()
const MOST_LOOKS = 4000

/** Remember what a work says of its pictures. Cheap to call again. */
export function learn(pictures: Record<string, Picture> | undefined) {
  if (!pictures || LEARNT.has(pictures)) return
  LEARNT.add(pictures)
  for (const [url, picture] of Object.entries(pictures)) {
    LOOKS.delete(url)
    LOOKS.set(url, picture)
  }
  for (const url of LOOKS.keys()) {
    if (LOOKS.size <= MOST_LOOKS) break
    LOOKS.delete(url)
  }
}

/** What the server said of a picture it keeps, when a page read it. */
export function lookOf(url: string): Picture | undefined {
  return LOOKS.get(url)
}

/**
 * Whether the server gives the pages WebP copies of the pictures it keeps
 * (`media.webp`), as it said last: its options say so, and are told here
 * before they are answered (see `useAuthOptions`). Off until it says
 * otherwise, as the setting is, and the pages are then given the pictures
 * themselves.
 */
let webpOffered = false
const webpWatchers = new Set<() => void>()

function watchWebp(watcher: () => void) {
  webpWatchers.add(watcher)
  return () => {
    webpWatchers.delete(watcher)
  }
}

/** What the server says of its WebP copies, told to every picture drawn. */
export function offerWebp(on: boolean) {
  if (webpOffered === on) return
  webpOffered = on
  for (const watcher of webpWatchers) watcher()
}

/**
 * Whether the pictures kept are offered as WebP copies, for what draws one:
 * drawn again when the server turns them on or off.
 */
export function useWebpOffered(): boolean {
  return useSyncExternalStore(watchWebp, () => webpOffered, () => false)
}

/**
 * The right file for an image in a role.
 *
 * A picture this server keeps is offered at the widths of its role's
 * ladder, as WebP while the server makes those copies (`webp`: as it said
 * last, unless the caller says) — and otherwise as itself, whole, in its
 * own proportions; either way as AVIF too where the night's copies reach
 * as wide. TMDB gets its ladder. TheTVDB publishes a thumbnail beside each
 * artwork — the same path with `_t` before the extension — which is used
 * for the small roles, with the original kept as a fallback because an old
 * upload is not guaranteed to have one. Anything else, including a URL
 * somebody typed by hand, is used as it is.
 */
export function sized(
  url: string,
  role: ImageRole,
  look: Picture | undefined = lookOf(url),
  webp: boolean = webpOffered,
): Sourced {
  const kept = KEPT.exec(url)
  if (kept) {
    const stem = `${kept[1]}${kept[2]}`
    const widths = keptWidths(role, look?.width)
    // AVIF only where its copies reach as wide as the role is offered: a
    // source the browser picks is the only one it looks at, and a narrower
    // one would draw a dense screen's picture soft.
    const largest = widths[widths.length - 1]!
    const covered = (look?.avif ?? []).filter((width) => width <= largest)
    const avif = covered.includes(largest) ? covered.map((width) => `${stem}-${width}.avif ${width}w`).join(', ') : undefined

    if (!webp) {
      // The picture itself, its own size giving the box its proportions,
      // under the AVIF copies where they reach as wide.
      return {
        src: url,
        ...(avif ? { sizes: SIZES[role], avif } : {}),
        ...(look?.width && look.height ? { width: look.width, height: look.height } : {}),
        original: url,
      }
    }

    // The middle of the ladder for a browser that reads no `srcset`.
    const drawn = widths[Math.min(1, widths.length - 1)]!
    return {
      src: `${stem}-${drawn}.webp`,
      srcSet: widths.map((width) => `${stem}-${width}.webp ${width}w`).join(', '),
      sizes: SIZES[role],
      avif,
      ...(look?.width && look.height
        ? { width: drawn, height: Math.max(1, Math.round((look.height * drawn) / look.width)) }
        : {}),
      original: url,
    }
  }

  const tmdb = TMDB.exec(url)
  const [, base, path] = tmdb ?? []
  if (base && path) {
    const ladder = TMDB_LADDER[role]
    if (!ladder.length) {
      return { src: url, original: url }
    }

    const beyond = TMDB_BEYOND[role]
    const steps = ladder.map((w) => `${base}w${w}${path} ${w}w`)
    if (beyond) {
      steps.push(`${base}${beyond.size}${path} ${beyond.width}w`)
    }

    return {
      src: `${base}w${ladder[Math.min(1, ladder.length - 1)]}${path}`,
      srcSet: steps.join(', '),
      sizes: SIZES[role],
      original: url,
    }
  }

  const [, stem, extension] = TVDB.exec(url) ?? []
  const small = role === 'card' || role === 'thumb' || role === 'headshot' || role === 'still'
  if (stem && extension && small && !stem.endsWith('_t')) {
    return { src: `${stem}_t${extension}`, original: url }
  }

  return { src: url, original: url }
}

/** Cover types as the server spells them. */
const COVER = {
  poster: 'poster',
  fanart: 'fanart',
  banner: 'banner',
  clearlogo: 'clearlogo',
  landscape: 'landscape',
} as const

/**
 * The image to show for a kind, preferring one a person chose.
 *
 * `images` arrives sorted by the merge engine — most-wanted first — so the
 * first match of a kind is already the best one a provider offered. A manual
 * image outranks it: somebody picked that on purpose.
 */
export function pick(images: Image[] | undefined, kind: string, season?: number, chosen?: string): Image | undefined {
  if (!images?.length) return undefined

  const matches = images.filter(
    (image) =>
      image.coverType === kind &&
      (season === undefined ? image.seasonNumber === undefined || image.seasonNumber === null : image.seasonNumber === season),
  )

  // The one a person chose to lead with, then one added by hand, then the best offered.
  return (chosen ? matches.find((image) => image.id === chosen) : undefined) ?? matches.find((image) => image.isManual) ?? matches[0]
}

/**
 * What a page reads a work's pictures from: its images and its choices, and
 * what the server says of the copies it keeps — learnt as they are asked
 * for, so that the picture drawn finds it.
 */
type Pictured = Pick<MediaItem, 'images' | 'primaryImages'> & Partial<Pick<MediaItem, 'pictures'>>

export function poster(item: Pictured, season?: number) {
  learn(item.pictures)
  return pick(item.images, COVER.poster, season, season === undefined ? item.primaryImages?.poster : undefined)?.url
}

/**
 * A season's own poster, where it has one: providers file it with the season
 * rather than with the work, and the work's own stands in otherwise.
 */
export function seasonPoster(item: Pictured & Pick<MediaItem, 'seasons'>, season: number) {
  const own = item.seasons?.find((s) => s.seasonNumber === season)
  return pick(own?.images, COVER.poster, season, own?.primaryImages?.poster)?.url ?? poster(item, season) ?? poster(item)
}

/** A season's pictures: filed with the season, or with the work under its number. */
export function seasonImages(item: Pick<MediaItem, 'images' | 'seasons'>, season: number): Image[] {
  const filed = [
    ...(item.seasons?.find((s) => s.seasonNumber === season)?.images ?? []),
    ...(item.images ?? []).filter((image) => image.seasonNumber === season),
  ]
  return filed.filter((image, index) => filed.findIndex((other) => other.id === image.id) === index)
}

export function backdrop(item: Pictured) {
  learn(item.pictures)
  return pick(item.images, COVER.fanart, undefined, item.primaryImages?.fanart)?.url ?? pick(item.images, COVER.landscape)?.url
}

/** The language a code names, in two letters where it has two: `eng` and `en-GB` are both `en`. */
function tongue(code: string | null | undefined): string | undefined {
  try {
    return code ? new Intl.Locale(code).language : undefined
  } catch {
    // `00`, a source's word for "none".
    return undefined
  }
}

/**
 * The work's own mark, where it says the title the page is read by.
 *
 * Providers file a logo in the language it is written in, and nearly all are
 * English: drawn in the title's place whatever it said, a French page was
 * headed "Spirited Away" and wrote "Le Voyage de Chihiro" nowhere. One stands
 * in only where it is in the reader's language, or in the work's own while the
 * title is the original one — "Interstellar" is the same mark in both — or
 * where a person added it by hand, who knew what it said. A logo filed under
 * no language is held to the title being the original one too.
 */
export function logo(
  item: Pick<MediaItem, 'images' | 'title' | 'originalTitle' | 'originalLanguage'> & Partial<Pick<MediaItem, 'pictures'>>,
  lang: string,
) {
  learn(item.pictures)
  const original = item.originalTitle === item.title
  const says = (image: Image) => {
    const written = tongue(image.language)
    return (
      image.isManual || written === lang || (original && (written === undefined || written === tongue(item.originalLanguage)))
    )
  }
  return pick(item.images?.filter(says), COVER.clearlogo)?.url
}

/**
 * The ratings worth showing, the one to lead with first.
 *
 * Only marks out of ten: anything with no value is not a rating, whatever the
 * provider called it, and anything above ten is TheTVDB's popularity figure,
 * which older entries still carry until their next refresh.
 */
export function ratingsOf(ratings: Rating[] | undefined): Rating[] {
  const real = (ratings ?? []).filter(
    (r) => typeof r.value === 'number' && r.value > 0 && r.value <= 10,
  )

  const byVotes = [...real].sort((a, b) => (b.votes ?? 0) - (a.votes ?? 0))
  const imdb = byVotes.find((r) => r.source === 'imdb')

  return imdb ? [imdb, ...byVotes.filter((r) => r !== imdb)] : byVotes
}

/**
 * The score to lead with: the same one Sonarr is given.
 *
 * IMDb's when there is one — it is what Skyhook serves, so it is the figure
 * Sonarr has always shown — and otherwise the one with the most votes behind
 * it. The server picks by the same rule; see `MediaItem::headline_rating`.
 */
export function headlineRating(ratings: Rating[] | undefined): Rating | undefined {
  return ratingsOf(ratings)[0]
}

/** Cast, in billing order, capped so a page is not a phone book. */
export function cast(credits: Credit[] | undefined, limit = 18): Credit[] {
  return (credits ?? [])
    .filter((c) => c.creditType === 'actor')
    .sort((a, b) => a.sortOrder - b.sortOrder)
    .slice(0, limit)
}

/** Everyone who is not on screen, with their job. */
export function crew(credits: Credit[] | undefined, limit = 12): Credit[] {
  return (credits ?? [])
    .filter((c) => c.creditType !== 'actor')
    .sort((a, b) => a.sortOrder - b.sortOrder)
    .slice(0, limit)
}

/**
 * The department a credit behind the camera is filed under: TMDB's, else the
 * one its kind belongs to — a director entered by hand directs.
 */
export function departmentOf(credit: Pick<Credit, 'department' | 'creditType'>): string {
  const given = credit.department?.trim()
  if (given) return given
  switch (credit.creditType) {
    case 'director':
      return 'Directing'
    case 'writer':
      return 'Writing'
    case 'producer':
      return 'Production'
    default:
      return 'Crew'
  }
}

/** A credit's job: TMDB's, else the one kept as its part — where every reader before found it — else its kind. */
export function jobOf(credit: Pick<Credit, 'job' | 'characterName' | 'creditType'>): string {
  return credit.job?.trim() || credit.characterName?.trim() || credit.creditType
}

/** One department of a crew: its jobs, each with everybody who did it. */
export interface Department {
  department: string
  jobs: { job: string; people: Credit[] }[]
}

/**
 * Everybody behind the camera a department at a time, in the order the
 * credits come — the most telling jobs first, as TMDB's are kept: directing,
 * writing, production, then music, camera, editing and the rest — each job
 * once with everybody who did it, each person once in a job.
 */
export function crewByDepartment(credits: Credit[] | undefined): Department[] {
  const departments: Department[] = []
  const behind = (credits ?? [])
    .filter((c) => c.creditType !== 'actor' && c.creditType !== 'guest')
    .sort((a, b) => a.sortOrder - b.sortOrder)
  for (const credit of behind) {
    const name = departmentOf(credit)
    let department = departments.find((d) => d.department === name)
    if (!department) {
      department = { department: name, jobs: [] }
      departments.push(department)
    }
    const job = jobOf(credit)
    let line = department.jobs.find((j) => j.job === job)
    if (!line) {
      line = { job, people: [] }
      department.jobs.push(line)
    }
    if (!line.people.some((p) => p.personName === credit.personName)) line.people.push(credit)
  }
  return departments
}

/**
 * A department's jobs as they are read: those the reader's language has one
 * word for on one line — a sound crew's ADR mixer, editor and recordist are
 * all "Postsynchronisation" in French — with everybody who did any of them,
 * each once.
 */
export function crewLines(jobs: Department['jobs'], label: (job: string) => string): { label: string; people: Credit[] }[] {
  const lines = new Map<string, Credit[]>()
  for (const { job, people } of jobs) {
    const line = lines.get(label(job)) ?? []
    line.push(...people.filter((p) => !line.some((other) => other.personName === p.personName)))
    lines.set(label(job), line)
  }
  return [...lines].map(([name, people]) => ({ label: name, people }))
}

/**
 * A work's videos in the order they are offered: the trailer chosen for the
 * work first — locked, or the one its sources lead with — then the sources'
 * own order.
 */
export function videosOf(item: Pick<MediaItem, 'videos' | 'trailerYoutubeId'>): Video[] {
  const chosen = item.trailerYoutubeId
  const isChosen = (video: Video) => Boolean(chosen) && video.site.toLowerCase() === 'youtube' && video.key === chosen
  return [...(item.videos ?? [])].sort(
    (a, b) => Number(isChosen(b)) - Number(isChosen(a)) || a.sortOrder - b.sortOrder,
  )
}

/** Where a video is kept, on its own site: YouTube's and Vimeo's pages; nothing for a site this does not know. */
export function videoPage(video: Pick<Video, 'site' | 'key'>): string | undefined {
  const key = encodeURIComponent(video.key)
  switch (video.site.toLowerCase()) {
    case 'youtube':
      return `https://www.youtube.com/watch?v=${key}`
    case 'vimeo':
      return `https://vimeo.com/${key}`
    default:
      return undefined
  }
}

/** Season numbers a work actually has episodes for, specials last. */
export function seasonNumbers(item: MediaItem): number[] {
  const numbers = new Set<number>()

  for (const episode of item.episodes ?? []) {
    numbers.add(episode.seasonNumber)
  }
  for (const season of item.seasons ?? []) {
    numbers.add(season.seasonNumber)
  }

  // Specials are season 0 and belong at the end, where a reader expects them,
  // not before the first season.
  return [...numbers].sort((a, b) => (a === 0 ? 1 : b === 0 ? -1 : a - b))
}

export function episodesOf(item: MediaItem, season: number) {
  return (item.episodes ?? [])
    .filter((e) => e.seasonNumber === season)
    .sort((a, b) => a.episodeNumber - b.episodeNumber)
}

/** `S01E02`, the way every release name and every client writes it. */
export function episodeCode(episode: Pick<Episode, 'seasonNumber' | 'episodeNumber'>): string {
  const two = (n: number) => String(n).padStart(2, '0')
  return `S${two(episode.seasonNumber)}E${two(episode.episodeNumber)}`
}

/**
 * When an episode airs, for sorting: the moment a provider knew, otherwise
 * midnight UTC on its date — the same instant Sonarr is given. Not for saying
 * whether it has aired, or when: see `airTime`.
 */
export function airsAt(episode: Pick<Episode, 'airDate' | 'airDateUtc'>): number | undefined {
  const raw = episode.airDateUtc ?? (episode.airDate ? `${episode.airDate}T00:00:00Z` : undefined)
  const time = raw ? Date.parse(raw) : Number.NaN
  return Number.isNaN(time) ? undefined : time
}

/** When an episode airs, as precisely as anybody knows it. */
export interface AirTime {
  /** The reader's own calendar date of it: `2026-09-22`. */
  day: string
  /** The moment, where a provider knew one. */
  moment?: Date
}

/**
 * A moment where a provider gave a full timestamp, and otherwise a day — the
 * date the network gave, which is the same day for every reader. Read as the
 * midnight UTC it is stored at, it moved to the evening before for anybody
 * west of Greenwich, and aired "in 8 hours" there. A value an override made
 * something else — a bare date, a typing slip — says a day at most, and
 * never breaks the page it is on.
 */
export function airTime(episode: Pick<Episode, 'airDate' | 'airDateUtc'>): AirTime | undefined {
  const utc = episode.airDateUtc?.trim()
  if (utc && /^\d{4}-\d{2}-\d{2}T/.test(utc)) {
    const moment = new Date(utc)
    if (!Number.isNaN(moment.getTime())) return { day: fmt.localDay(moment), moment }
  }

  const day = [utc, episode.airDate?.trim()].find((v): v is string => !!v && /^\d{4}-\d{2}-\d{2}$/.test(v))
  return day ? { day } : undefined
}

/**
 * The value to hand a date formatter for it: the moment, so the day comes out
 * the reader's own, or the day as it was given.
 */
export function airValue(time: AirTime | undefined): string | undefined {
  return time?.moment?.toISOString() ?? time?.day
}

/** Whether it has aired by `now`: a moment once it is past, a day once it is over. */
export function hasAired(time: AirTime, now = new Date()): boolean {
  return time.moment ? time.moment.getTime() <= now.getTime() : time.day < fmt.localDay(now)
}

/**
 * How far off it is: in hours or minutes for a moment later the same day, and
 * otherwise in the reader's calendar days — never an hour made up for an
 * episode nobody gave a time.
 */
export function airsWhen(time: AirTime, locale: string, now = new Date()): string {
  if (time.moment && time.day === fmt.localDay(now)) {
    return fmt.relative(time.moment.toISOString(), locale) ?? fmt.dayDistance(time.day, locale, now)
  }
  return fmt.dayDistance(time.day, locale, now)
}

/** The regular episodes in airing order, specials left out. */
function regular(item: MediaItem): Episode[] {
  return (item.episodes ?? [])
    .filter((e) => e.seasonNumber > 0 && airTime(e) !== undefined)
    .sort((a, b) => (airsAt(a) ?? 0) - (airsAt(b) ?? 0))
}

/** The next regular episode to air, if one is known: tonight's until tonight is over. */
export function nextEpisode(item: MediaItem, now = new Date()): Episode | undefined {
  return regular(item).find((e) => !hasAired(airTime(e)!, now))
}

/** The last regular episode to have aired by `now`. */
export function latestEpisode(item: MediaItem, now = new Date()): Episode | undefined {
  return regular(item)
    .filter((e) => hasAired(airTime(e)!, now))
    .at(-1)
}

/** The seasons either side of `season` in reading order, specials last. */
export function adjacentSeasons(item: MediaItem, season: number): { before?: number; after?: number } {
  const numbers = seasonNumbers(item)
  const at = numbers.indexOf(season)
  return {
    before: at > 0 ? numbers[at - 1] : undefined,
    after: at >= 0 ? numbers[at + 1] : undefined,
  }
}

/** The episodes either side of one, in reading order across seasons. */
export function adjacentEpisodes(
  item: MediaItem,
  episode: Pick<Episode, 'seasonNumber' | 'episodeNumber'>,
): { before?: Episode; after?: Episode } {
  const order = seasonNumbers(item).flatMap((n) => episodesOf(item, n))
  const at = order.findIndex(
    (e) => e.seasonNumber === episode.seasonNumber && e.episodeNumber === episode.episodeNumber,
  )
  return at < 0 ? {} : { before: order[at - 1], after: order[at + 1] }
}

/** Every image of one kind, a person's choice first, then in the order given. */
export function imagesOf(item: Pick<MediaItem, 'images'>, kind: string): Image[] {
  return (item.images ?? [])
    .filter(
      (image) =>
        image.coverType === kind && (image.seasonNumber === undefined || image.seasonNumber === null),
    )
    .sort((a, b) => Number(b.isManual) - Number(a.isManual) || a.sortOrder - b.sortOrder)
}

/**
 * Whether a work has a source elsewhere — an identifier a refresh asks a
 * provider by. Without one, nothing ever overwrites a field, so a lock keeps
 * it from nothing: the interface shows none on such a work.
 */
export function hasSources(item: Pick<MediaItem, 'externalIds'>): boolean {
  return Object.values(item.externalIds ?? {}).some((value) =>
    Array.isArray(value) ? value.length > 0 : value !== undefined && value !== null && value !== '',
  )
}

/** Whether a person has claimed this field, so the interface can say so. */
export function isLocked(item: Pick<MediaItem, 'lockedFields'>, path: string): boolean {
  return (item.lockedFields ?? []).includes(path)
}

/**
 * What to call a season: its own title if it has a real one, otherwise its
 * number in the reader's language.
 *
 * Providers name most seasons "Season 1" or "Specials" in English, which is a
 * placeholder rather than a title; a real one — the part title an anime uses —
 * is worth showing instead. So is the series' own name, alone or with the
 * season's number, which said "Stranger Things › Stranger Things" above an
 * episode: given the series, it is read as the placeholder it is.
 */
export function seasonName(
  title: string | undefined,
  number: number,
  byNumber: (n: number) => string,
  series?: Pick<MediaItem, 'title' | 'originalTitle'>,
): string {
  const given = title?.trim()
  if (!given) return byNumber(number)
  const generic = /^(season|saison|series|specials?|hors-s\u00e9rie)\s*\d*$/i
  const nothingMore = [series?.title, series?.originalTitle].some((name) => {
    if (!name || !given.toLowerCase().startsWith(name.toLowerCase())) return false
    const rest = given.slice(name.length).replace(/^[\s:\u2013\u2014-]+/, '')
    return rest === '' || rest === String(number) || generic.test(rest)
  })
  return nothingMore || generic.test(given) ? byNumber(number) : given
}

/**
 * What to call an episode: its own title, or its number in the reader's
 * language where nobody has named it yet. TheTVDB files such a one as `TBA`,
 * and several sources as "Episode 2": both are placeholders, and Sonarr is
 * sent the first as it stands (`UNTITLED` in src/wire/sonarr.rs).
 */
export function episodeName(title: string | null | undefined, number: number, byNumber: (n: number) => string): string {
  const given = title?.trim()
  const placeholder = /^(tba|tbd|to be (announced|determined))$/i
  const numbered = /^[e\u00e9]pisode\s*(\d+)$/i.exec(given ?? '')
  return !given || placeholder.test(given) || Number(numbered?.[1]) === number ? byNumber(number) : given
}
