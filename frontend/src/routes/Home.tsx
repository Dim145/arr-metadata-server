/**
 * The way in.
 *
 * A catalogue's front page should show the catalogue, not explain it: one work
 * given the room a poster deserves, then rows that say something of their
 * own — what is on this week, what the selections hold, a genre to be in the
 * mood for, what the season brings, what came in with a trailer to watch.
 * Rows of "series" and "films" said nothing the catalogue's own page does
 * not, twelve at a time. A work has its turn once: five rows drawn from the
 * same recent works were the same dozen posters over and over.
 *
 * The featured work is one of those the providers rank highest, which is as
 * close to an opinion as this server is willing to have; the selections are
 * whoever maintains it having one. It does not turn like a carousel: it is
 * the work of the day, and says so.
 */

import { useQueries, useQuery } from '@tanstack/react-query'
import { useState } from 'react'
import { Link } from 'react-router'

import { Artwork, Placeholder, PosterCard, PosterShelf, Score, VEILED, Veil, useVeiled } from '../components/media'
import { ProgrammersNote } from '../components/ProgrammersNote'
import { Trailer } from '../components/Theatre'
import { Button, Chip, EmptyState, Genre, Glyph, Label, SectionTitle, Shelf, Skeleton } from '../components/ui'
import { useCuratedLists, useMe, useRegion } from '../lib/hooks'
import { api, query, segment } from '../lib/api'
import { cn } from '../lib/cn'
import { genrePath } from '../lib/facets'
import * as fmt from '../lib/format'
import { useI18n } from '../lib/i18n'
import { genreLabel, listedGenres } from '../lib/labels'
import { airTime, backdrop, episodeName, headlineRating, logo, poster } from '../lib/media'
import { forAdults, useAdultPostersShown } from '../lib/prefs'
import { forget, useRecent } from '../lib/recent'
import { chartQuery, formatDay, seasonOf, seasonPath } from '../lib/seasons'
import { useTheme } from '../lib/theme'
import type { Calendar, CalendarEntry, CatalogueFacets, CuratedList, CuratedListPage, ItemPage, MediaItem } from '../lib/types'
import { framesOf, HALF_A_ROW, notYetShown, spanCode, type Frame } from '../lib/week'

/** How many of the most followed series and films the featured work is drawn from. */
const CONTENDERS = 4

/** How many arrivals are read: enough to find a row of them with a trailer. */
const ARRIVALS = 36

/** The fewest arrivals with a trailer that make a row of their own. */
const WITH_TRAILER = 4

/** How many selections have a row: the rest are a link away. */
const SELECTIONS = 2

/** How many works of the week have a frame: the rest are the schedule's. */
const FRAMES = 16

/** How many genres are a door each: a row at the widest, two by two on a phone. */
const DOORS = 4

export function Home() {
  const { t, lang } = useI18n()
  const adult = useAdultPostersShown()

  const series = useQuery({
    queryKey: ['home', 'series', lang],
    queryFn: () => api.get<ItemPage>(`/items${query({ kind: 'series', limit: CONTENDERS, language: lang })}`),
  })

  const films = useQuery({
    queryKey: ['home', 'movie', lang],
    queryFn: () => api.get<ItemPage>(`/items${query({ kind: 'movie', limit: CONTENDERS, language: lang })}`),
  })

  const added = useQuery({
    queryKey: ['home', 'added', lang],
    queryFn: () => api.get<ItemPage>(`/items${query({ sort: 'added', limit: ARRIVALS, language: lang })}`),
  })

  const week = useWeek()
  const season = useSeason()

  const loading = series.isPending || films.isPending
  const everything = [...(series.data?.items ?? []), ...(films.data?.items ?? [])]
  // The work at the top: one of the most followed series and films, a
  // different one each day rather than the same one for ever — the same one
  // all day, so a page left open and reloaded does not shuffle. Never one
  // for adults for a reader who has not asked to see their pictures: the
  // plate is the whole width of the screen.
  const heroes = everything.filter((item) => backdrop(item) && (adult || !forAdults(item)))
  const now = new Date()
  const dayOfYear = Math.floor((now.getTime() - new Date(now.getFullYear(), 0, 0).getTime()) / 86_400_000)
  const featured = heroes.length ? heroes[dayOfYear % heroes.length] : everything.find((item) => adult || !forAdults(item))

  if (loading) {
    return <HomeSkeleton />
  }

  if (series.isError || films.isError) {
    return (
      <div className="pt-16">
        <EmptyState kind="error" title={t.home.loadFailed} />
      </div>
    )
  }

  if (!everything.length) {
    return <FirstVisit />
  }

  // A work has its turn once: what the plate and the week show is left out of
  // the season's row, and what that row shows is left out of the last one.
  // Neither a selection, which is somebody's list, nor what the reader opened
  // themselves gives up a place, or takes one.
  const above = new Set([...(featured ? [featured.id] : []), ...week.frames.map((frame) => frame.workId)])
  // The season's row goes where next to nothing is left of it: its page is in
  // the menu, and one poster in a row of six is a hole.
  const unseen = season.fresh.filter((entry) => !above.has(entry.workId)).slice(0, 12)
  const fresh = unseen.length >= HALF_A_ROW ? unseen : []
  const further = new Set([...above, ...fresh.map((entry) => entry.workId)])

  return (
    <div className="pb-8">
      {featured ? <Featured item={featured} /> : null}
      {/* Why it is the work of the day, where somebody said so: under the
          plate, which has no room to spare on a phone. Nothing where nobody
          did, for whoever may write one too: the administration's page of
          notes is where one is begun, not the way in. */}
      {featured ? <ProgrammersNote scope="work" id={featured.id} offer={false} className="mt-8" /> : null}

      <div className="mt-16 space-y-16">
        <ThisWeek week={week} />

        <RecentlyViewed />

        <Selections />

        <Doors works={[...everything, ...(added.data?.items ?? [])]} not={featured?.id} pending={added.isPending} />

        <ThisSeason season={season} entries={fresh} />

        {/* Drawn once what is above it is known, or its posters would change
            places as each row came in. */}
        {added.data?.items.length ? (
          week.pending || season.pending ? (
            <RowPlaceholder />
          ) : (
            <Arrivals items={notYetShown(added.data.items, further)} total={added.data.total} />
          )
        ) : null}
      </div>
    </div>
  )
}

/**
 * The plate's picture stepping back as the page is scrolled past it: it
 * fades into the ink and drops behind the scroll a little, while the title
 * goes on as text does — the projector dimming as the reader walks in. The
 * entrance's own keyframes, `strike`, played backwards over the plate's own
 * height, which is the length of scroll it takes to leave the screen.
 *
 * Driven by the page's scroll alone, with no script: where the browser does
 * not drive animations by scrolling, or the reader has asked for less
 * movement, the picture simply stays as it is. The parts of `animation` are
 * set one by one, so that no shorthand put after them resets the timeline.
 */
const STEPS_BACK = [
  'motion-safe:supports-[(animation-timeline:scroll())_and_(animation-range:0%_100%)]:[animation-name:strike]',
  'motion-safe:supports-[(animation-timeline:scroll())_and_(animation-range:0%_100%)]:[animation-duration:auto]',
  'motion-safe:supports-[(animation-timeline:scroll())_and_(animation-range:0%_100%)]:[animation-timing-function:linear]',
  'motion-safe:supports-[(animation-timeline:scroll())_and_(animation-range:0%_100%)]:[animation-fill-mode:both]',
  'motion-safe:supports-[(animation-timeline:scroll())_and_(animation-range:0%_100%)]:[animation-direction:reverse]',
  'motion-safe:supports-[(animation-timeline:scroll())_and_(animation-range:0%_100%)]:[animation-timeline:scroll()]',
  'motion-safe:supports-[(animation-timeline:scroll())_and_(animation-range:0%_100%)]:[animation-range:0_30rem]',
  'sm:motion-safe:supports-[(animation-timeline:scroll())_and_(animation-range:0%_100%)]:[animation-range:0_34rem]',
  'lg:motion-safe:supports-[(animation-timeline:scroll())_and_(animation-range:0%_100%)]:[animation-range:0_30rem]',
].join(' ')

/**
 * The work at the top.
 *
 * The backdrop is laid edge to edge and cut with a gradient rather than a blur,
 * so the text sits on ink instead of on a smeared image — cheaper to paint and
 * far easier to read. The ink keeps to the text: the column it is set in on a
 * wide screen, with the picture clear past it, and the block at the foot on a
 * narrower one, with the picture clear above (`wash-column`, `wash-foot`).
 */
function Featured({ item }: { item: MediaItem }) {
  const { t, lang, locale } = useI18n()
  const [theme] = useTheme()
  const art = backdrop(item)
  const sheet = poster(item)
  // Logos are drawn white, for a dark ground: on paper the title is set in words.
  const mark = theme === 'light' ? undefined : logo(item, lang)
  const rating = headlineRating(item.ratings)
  const [playing, setPlaying] = useState(false)

  return (
    <section className="relative mx-[calc(50%-50vw)] w-screen">
      <div className={cn('dissolve relative h-[30rem] overflow-hidden sm:h-[34rem] lg:h-[30rem]', STEPS_BACK)}>
        {art ? (
          <Artwork
            url={art}
            role="backdrop"
            eager
            alt=""
            aria-hidden
            fetchPriority="high"
            // Over the text rather than behind it, on a narrow screen: cut to
            // the part that shows, it is a scene and not a strip of one.
            className="fade-in h-[19rem] w-full object-cover object-top sm:h-[24rem] lg:h-full"
          />
        ) : (
          <div className="size-full bg-ink-raised" />
        )}

        <div className="wash-column absolute inset-0 hidden lg:block" />
        <div className="absolute inset-x-0 top-[13rem] h-24 bg-gradient-to-t from-ink to-transparent sm:top-[18rem] lg:top-auto lg:bottom-0 lg:h-32" />
        <div className="absolute inset-x-0 top-[19rem] bottom-0 bg-ink sm:top-[24rem] lg:hidden" />
      </div>

      {/* Clipped on the sides alone, for the wash that runs past them: a title
          of many lines may rise over the picture, and is not cut. */}
      <div className="absolute inset-0 overflow-x-clip">
        <div className="mx-auto flex h-full max-w-7xl items-end px-4 pb-8 sm:px-6">
          <div className="wash-foot relative isolate flex w-full items-end gap-5">
            {sheet ? (
              <Artwork
                url={sheet}
                role="poster"
                eager
                alt={t.a11y.poster(item.title)}
                className="strike hidden w-28 rounded-plate border border-rule-bright shadow-[var(--shadow-plate)] sm:block lg:w-36"
                fallback={
                  <Placeholder
                    title={item.title}
                    kind={item.kind}
                    label={t.a11y.poster(item.title)}
                    className="hidden aspect-2/3 w-28 rounded-plate border border-rule-bright shadow-[var(--shadow-plate)] sm:grid lg:w-36"
                  />
                }
              />
            ) : null}

            <div className="strike max-w-2xl" style={{ animationDelay: '80ms' }}>
              {/* Why this one: it is another tomorrow. */}
              <Label>{item.kind === 'series' ? t.home.seriesOfTheDay : t.home.filmOfTheDay}</Label>

              {/* The work's own mark where it has one, as a cinema's front
                  does: the title stays the heading, for whoever reads rather
                  than looks. A light hairline round it keeps a dark logo from
                  sinking into the ink. */}
              {mark ? (
                <>
                  <h1 className="sr-only">{item.title}</h1>
                  <Artwork
                    url={mark}
                    role="logo"
                    eager
                    alt=""
                    className="mt-3 max-h-20 w-auto max-w-[min(100%,26rem)] object-contain object-left [filter:drop-shadow(0_0_1px_rgb(255_255_255/0.55))_drop-shadow(0_8px_18px_rgb(0_0_0/0.65))] sm:max-h-28 lg:max-h-36"
                  />
                </>
              ) : (
                <h1 className="mt-2 font-display text-3xl leading-[1.05] font-medium text-bone sm:text-4xl lg:text-5xl">
                  {item.title}
                </h1>
              )}

              <div className="mt-4 flex flex-wrap items-center gap-x-4 gap-y-2">
                {item.year ? (
                  <span className="font-mono text-sm text-bone-dim tabular-nums">{item.year}</span>
                ) : null}
                {fmt.runtime(item.runtime, locale) ? (
                  <span className="text-sm text-bone-dim">{fmt.runtime(item.runtime, locale)}</span>
                ) : null}
                {item.genres.slice(0, 3).map((genre) => (
                  <Genre key={genre} name={genre} />
                ))}
                {/* On a phone the score ring made the line wrap; the page it
                    opens says it. */}
                {rating?.value ? (
                  <span className="hidden sm:block">
                    <Score value={rating.value} size="sm" />
                  </span>
                ) : null}
              </div>

              {item.overview ? (
                <p className="mt-4 line-clamp-2 max-w-xl text-sm leading-relaxed text-bone-dim sm:line-clamp-3 lg:max-w-lg">
                  {item.overview}
                </p>
              ) : null}

              <div className="mt-5 flex flex-wrap items-center gap-3">
                <Link
                  to={`/work/${item.id}`}
                  className="inline-flex min-h-11 items-center gap-2 rounded-full bg-[linear-gradient(135deg,var(--color-vermillion),color-mix(in_srgb,var(--color-vermillion)_70%,var(--color-brass)))] px-5 text-sm font-medium text-ink shadow-[var(--shadow-lift)] transition-[filter] duration-200 hover:brightness-110"
                >
                  {t.home.open}
                  <Glyph name="chevronRight" className="size-4" />
                </Link>
                {item.trailerYoutubeId ? (
                  <Button onClick={() => setPlaying(true)}>
                    <Glyph name="play" className="size-4" />
                    {t.trailer.play}
                  </Button>
                ) : null}
              </div>
            </div>
          </div>
        </div>
      </div>

      {item.trailerYoutubeId ? (
        <Trailer youtubeId={item.trailerYoutubeId} title={item.title} open={playing} onClose={() => setPlaying(false)} />
      ) : null}
    </section>
  )
}

/** The way from a row to the whole of what it is a window onto, and how many that is. */
function SeeAll({ to, label, total }: { to: string; label: string; total?: number }) {
  const { t, locale } = useI18n()

  return (
    <Link
      to={to}
      className="flex min-h-11 shrink-0 items-center gap-1.5 text-sm whitespace-nowrap text-bone-dim transition-colors duration-200 hover:text-vermillion"
    >
      {/* The short word on a phone, where the full one broke in two beside a
          heading that broke in two as well. */}
      <span className="sm:hidden">{t.home.seeAll}</span>
      <span className="hidden sm:inline">{label}</span>
      {total !== undefined ? (
        <span className="font-mono text-xs text-bone-faint tabular-nums">{fmt.count(total, locale)}</span>
      ) : null}
      <Glyph name="chevronRight" className="size-3.5" />
    </Link>
  )
}

function Row({
  title,
  to,
  items,
  total,
  mixed = false,
}: {
  title: string
  to: string
  items: MediaItem[]
  total: number
  /** Series and films together, so each card says which it is. */
  mixed?: boolean
}) {
  const { t } = useI18n()

  return (
    <section>
      <SectionTitle action={<SeeAll to={to} label={t.home.seeAll} total={total} />}>{title}</SectionTitle>

      <PosterShelf label={title}>
        {items.map((item) => (
          <PosterCard key={item.id} item={item} to={`/work/${item.id}`} kind={mixed} />
        ))}
      </PosterShelf>
    </section>
  )
}

/**
 * What came in lately — the ones with a trailer first in line, where there
 * are enough of them to fill a row: a new arrival is met by watching its
 * trailer, and its page has the button. Otherwise every arrival, as they came.
 */
function Arrivals({ items, total }: { items: MediaItem[]; total: number }) {
  const { t } = useI18n()
  const trailed = items.filter((item) => item.trailerYoutubeId)
  const trailers = trailed.length >= WITH_TRAILER

  return (
    <Row
      title={trailers ? t.home.newWithTrailer : t.home.recentlyAdded}
      to="/browse?order=added"
      items={(trailers ? trailed : items).slice(0, 12)}
      total={total}
      mixed
    />
  )
}

/**
 * The next seven days, as the schedule has them: today and the six days after
 * it, as the reader's calendar has them — and the same dates at midnight UTC,
 * where an episode with only a date is stored: from this hour on, tonight's
 * episode was already "past". A frame a work (`framesOf`).
 */
function useWeek() {
  const { lang } = useI18n()
  const { region, pending } = useRegion()
  const today = new Date()
  today.setHours(0, 0, 0, 0)
  const end = new Date(today)
  end.setDate(today.getDate() + 7)
  const utcMidnight = (d: Date) => Date.UTC(d.getFullYear(), d.getMonth(), d.getDate())
  const from = new Date(Math.min(today.getTime(), utcMidnight(today))).toISOString()
  const to = new Date(Math.max(end.getTime(), utcMidnight(end))).toISOString()
  const first = fmt.localDay(today)
  const last = fmt.localDay(new Date(end.getTime() - 1))

  const week = useQuery({
    queryKey: ['home', 'week', first, lang, region],
    queryFn: () => api.get<Calendar>(`/calendar${query({ from, to, language: lang, region })}`),
    enabled: !pending,
  })

  const works = new Map((week.data?.works ?? []).map((w) => [w.id, w]))
  // By the reader's day, a film after the day's episodes as the schedule
  // lists it; otherwise in the order the server gave, which is when each airs.
  const dayOf = (entry: CalendarEntry) => (entry.kind === 'release' ? entry.date : airTime(entry.episode)?.day)
  const rank = (entry: CalendarEntry) => (entry.kind === 'release' ? 1 : 0)
  const entries = (week.data?.entries ?? [])
    .flatMap((entry) => {
      const day = dayOf(entry)
      return day !== undefined && day >= first && day <= last ? [{ entry, day }] : []
    })
    .sort((a, b) => a.day.localeCompare(b.day) || rank(a.entry) - rank(b.entry))

  return { works, frames: framesOf(entries).slice(0, FRAMES), pending: week.isPending }
}

/**
 * A row's place, kept while its reading is out. The rows arrive in the order
 * their requests answer, not the order of the page, and each one drawn above
 * those already there pushed the whole page down — a layout shift at every
 * arrival. A row that turns out empty gives its place back, which is rare
 * enough to be the one shift left.
 */
function RowPlaceholder() {
  return (
    <section aria-hidden className="space-y-4">
      <Skeleton className="h-7 w-40" />
      <PosterShelf>
        {Array.from({ length: 6 }, (_, index) => (
          <div key={index} className="space-y-2.5">
            <Skeleton className="aspect-2/3 w-full" />
            <Skeleton className="h-4 w-3/4" />
          </div>
        ))}
      </PosterShelf>
    </section>
  )
}

/**
 * The next seven days, as a row of frames: what is on, when, in the reader's
 * own time — and the films coming out, on their day, after its episodes. One
 * frame a work, which says so where a series or a season begins: the row of
 * posters that said it a second time, under the same week, is gone. A row
 * that scrolls, its ends said, as every row of the page does, the frames
 * narrow enough for five or six across a wide screen. Left out when nothing
 * is.
 */
function ThisWeek({ week }: { week: ReturnType<typeof useWeek> }) {
  const { t } = useI18n()
  const { works, frames, pending } = week

  if (pending) return <RowPlaceholder />
  if (!frames.length) return null

  return (
    // A region named for the row, for whoever walks the page by landmarks:
    // the week is the one row that is not a shelf of posters.
    <section aria-label={t.home.thisWeek}>
      <SectionTitle action={<SeeAll to="/calendar" label={t.home.fullSchedule} />}>{t.home.thisWeek}</SectionTitle>

      <Shelf
        label={t.home.thisWeek}
        className="-mt-2 -mr-4 -ml-2 sm:-mr-6"
        listClassName="gap-3 pt-2 pr-4 pb-2 pl-2 sm:pr-6"
      >
        {frames.map((frame) => (
          <li key={frame.workId} className="w-56 shrink-0 snap-start">
            <WeekFrame frame={frame} work={works.get(frame.workId)} />
          </li>
        ))}
      </Shelf>
    </section>
  )
}

/**
 * The genres the catalogue holds most of, each a door onto its page behind a
 * picture of one of its works: between two rows of posters, which are lists,
 * the one row that asks what the reader is in the mood for.
 *
 * The pictures are of works the page has read already, each used once, a work
 * filed under the genre first before one merely carrying it. Nothing for
 * adults, and nothing at all where the catalogue is too small to furnish a
 * row of them.
 */
function Doors({ works, not, pending }: { works: MediaItem[]; not: string | undefined; pending: boolean }) {
  const { t, lang, locale } = useI18n()
  const facets = useQuery({
    queryKey: ['facets', 'home'],
    queryFn: () => api.get<CatalogueFacets>('/facets'),
    staleTime: 10 * 60_000,
  })

  if (pending || facets.isPending) return <RowPlaceholder />

  // A work's genres are in the language it was read in, the catalogue's in
  // English: the French names are where the two meet.
  const same = (genre: string) => genreLabel(genre, 'fr').toLowerCase()
  const used = new Set(not ? [not] : [])
  const pictured = works.filter((item) => backdrop(item) && !forAdults(item))
  const doors = (facets.data?.genres ?? []).flatMap((genre) => {
    const carrying = pictured.filter((item) => !used.has(item.id) && listedGenres(item.genres).some((g) => same(g) === same(genre.value)))
    const work = carrying.find((item) => same(listedGenres(item.genres)[0] ?? '') === same(genre.value)) ?? carrying[0]
    if (!work) return []
    used.add(work.id)
    return [{ genre, art: backdrop(work)! }]
  })
  if (doors.length < DOORS) return null

  return (
    <section aria-label={t.home.doors}>
      <SectionTitle action={<SeeAll to="/browse" label={t.home.allGenres} />}>{t.home.doors}</SectionTitle>
      <ul className="grid grid-cols-2 gap-3 sm:gap-4 lg:grid-cols-4">
        {doors.slice(0, DOORS).map(({ genre, art }) => (
          <li key={genre.value}>
            <Link
              to={genre.slug ? `/genre/${genre.slug}` : genrePath(genre.value)}
              className="group relative block aspect-4/3 overflow-hidden rounded-panel border border-rule bg-ink-high transition-colors duration-150 hover:border-vermillion/45 sm:aspect-video"
            >
              <Artwork url={art} role="still" alt="" className="size-full object-cover" />
              {/* Ink at the foot alone, where the words are. */}
              <span
                aria-hidden
                className="absolute inset-0 bg-[linear-gradient(to_top,var(--color-ink)_0,color-mix(in_srgb,var(--color-ink)_86%,transparent)_3.25rem,transparent_7.5rem)]"
              />
              <span className="absolute inset-x-0 bottom-0 flex items-baseline justify-between gap-3 px-3.5 pb-3 sm:px-4">
                <span className="min-w-0 truncate font-display text-lg text-bone transition-colors duration-150 group-hover:text-vermillion">
                  {genreLabel(genre.value, lang)}
                </span>
                <span aria-hidden className="font-mono text-xs text-bone-dim tabular-nums">
                  {fmt.count(genre.count, locale)}
                </span>
                <span className="sr-only">{t.browse.results(genre.count)}</span>
              </span>
            </Link>
          </li>
        ))}
      </ul>
    </section>
  )
}

/**
 * What was opened lately, from this browser's own memory: the way back to
 * the work left half-read, before the rows of everything else. Nothing when
 * there is nothing — a shelf that says "nothing yet" is a shelf for its own
 * sake.
 */
function RecentlyViewed() {
  const { t } = useI18n()
  const recent = useRecent()

  if (!recent.length) return null

  return (
    <section>
      <SectionTitle
        action={
          <button
            type="button"
            onClick={forget}
            title={t.home.recentHint}
            className="flex min-h-11 cursor-pointer items-center gap-1.5 text-sm text-bone-dim transition-colors duration-200 hover:text-vermillion"
          >
            <Glyph name="close" className="size-3.5" />
            {t.home.recentClear}
          </button>
        }
      >
        {t.home.recent}
      </SectionTitle>

      <PosterShelf label={t.home.recent}>
        {recent.map((work) => (
          <PosterCard
            key={work.id}
            to={`/work/${work.id}`}
            kind
            // As much of the work as the shelf kept: enough for a card, and
            // for the veil over an adult work's poster, as on every row.
            item={{
              id: work.id,
              title: work.title,
              kind: work.kind,
              year: work.year,
              images: work.poster
                ? [{ id: `recent-${work.id}`, coverType: 'poster', url: work.poster, sortOrder: 0, isManual: false }]
                : [],
              ratings: work.rating ? [work.rating] : [],
              isAdult: work.isAdult,
              contentRating: work.contentRating,
              isManual: false,
              externalIds: {},
            }}
          />
        ))}
      </PosterShelf>
    </section>
  )
}

/**
 * The selections, while there are some: the first two, each a row of its
 * works under its name and its few lines — the catalogue's own programmes,
 * as a cinémathèque prints its seasons — and the rest a link away.
 */
function Selections() {
  const { t, lang } = useI18n()
  const lists = useCuratedLists()
  const all = lists.data?.lists ?? []
  const shown = all.slice(0, SELECTIONS)

  // Each selection is read here, with the list page's own query so going
  // there from here costs nothing — and so that the row leading to all of
  // them is drawn only once a selection is: drawn first, its negative margin
  // pulled the sections' place up, and the page dropped back as they came.
  const pages = useQueries({
    queries: shown.map((list) => ({
      queryKey: ['list', list.slug, lang],
      queryFn: () => api.get<CuratedListPage>(`/lists/${segment(list.slug)}${query({ language: lang })}`),
    })),
  })

  if (lists.isPending || pages.some((page) => page.isPending)) return <RowPlaceholder />
  if (!all.length) return null
  const drawn = pages.some((page) => (page.data?.items.length ?? 0) > 0)

  return (
    <>
      {shown.map((list, i) => (
        <Selection key={list.id} list={list} page={pages[i]?.data} />
      ))}
      {drawn && all.length > SELECTIONS ? (
        <div className="-mt-10 flex justify-end">
          <SeeAll to="/lists" label={t.home.allSelections} total={all.length} />
        </div>
      ) : null}
    </>
  )
}

function Selection({ list, page }: { list: CuratedList; page: CuratedListPage | undefined }) {
  const { t } = useI18n()
  const items = page?.items ?? []

  if (!items.length) return null

  return (
    <section>
      <SectionTitle action={<SeeAll to={`/lists/${list.slug}`} label={t.home.wholeSelection} total={page?.total} />}>
        {list.name}
      </SectionTitle>
      {list.description ? (
        <p className="-mt-2 mb-6 line-clamp-2 max-w-prose text-sm leading-relaxed text-bone-dim">{list.description}</p>
      ) : null}
      <PosterShelf label={list.name}>
        {items.slice(0, 12).map((item) => (
          <PosterCard key={item.id} item={item} to={`/work/${item.id}`} kind />
        ))}
      </PosterShelf>
    </section>
  )
}

/**
 * What the season brings: its new series, the series back for another
 * season, its films, the most followed first.
 */
function useSeason() {
  const { lang } = useI18n()
  const at = seasonOf(new Date())

  // The season page's own query, so going there from here costs nothing.
  const chart = useQuery(chartQuery(at, lang))

  const works = new Map((chart.data?.works ?? []).map((w) => [w.id, w]))
  const held = (chart.data?.entries ?? []).filter((e) => works.has(e.workId))
  const fresh = held
    .filter((e) => e.kind !== 'continuing')
    .sort((a, b) => (works.get(b.workId)!.popularity ?? -1) - (works.get(a.workId)!.popularity ?? -1))

  // The season's works, as its page counts them.
  return { at, works, fresh, total: new Set(held.map((e) => e.workId)).size, pending: chart.isPending }
}

/** The season's row, of what the page has not shown already. Left out when it brings nothing the catalogue holds. */
function ThisSeason({
  season: { at, works, total, pending },
  entries,
}: {
  season: ReturnType<typeof useSeason>
  entries: ReturnType<typeof useSeason>['fresh']
}) {
  const { t, locale } = useI18n()

  if (pending) return <RowPlaceholder />
  if (!entries.length) return null

  const day = (value: string) => formatDay(value, locale, { day: 'numeric', month: 'short' })

  return (
    <section>
      <SectionTitle
        action={
          <SeeAll to={seasonPath(at)} label={t.home.wholeSeason} total={total} />
        }
      >
        {t.home.thisSeason(at.season, at.year)}
      </SectionTitle>

      <PosterShelf label={t.home.thisSeason(at.season, at.year)}>
        {entries.map((entry) => {
          const work = works.get(entry.workId)!
          const kind =
            entry.kind === 'film'
              ? t.seasons.badges.film
              : entry.kind === 'newSeries'
                ? t.seasons.badges.newSeries
                : t.seasons.badges.season(entry.seasonNumber ?? 0)
          return (
            <PosterCard
              key={`${entry.workId}-${entry.seasonNumber ?? ''}`}
              item={work}
              to={
                entry.kind === 'newSeason' && entry.seasonNumber !== undefined
                  ? `/work/${work.id}/season/${entry.seasonNumber}`
                  : `/work/${work.id}`
              }
              note={`${kind} · ${day(entry.starts)}`}
            />
          )
        })}
      </PosterShelf>
    </section>
  )
}

/**
 * A day of the strip as its frames say it: today and tomorrow in words; after
 * that the weekday, which within a week says which day without a date.
 */
function frameDay(day: string, locale: string): string {
  return day <= fmt.localDay(new Date(Date.now() + 86_400_000))
    ? fmt.dayDistance(day, locale)
    : new Intl.DateTimeFormat(locale, { weekday: 'short', timeZone: 'UTC' }).format(new Date(`${day}T00:00:00Z`))
}

/** The day, and the hour where one is known, a frame is stamped with. */
const STAMP =
  'absolute top-1.5 left-1.5 rounded-card bg-ink/85 px-1.5 py-0.5 font-mono text-caption font-medium text-bone tabular-nums first-letter:uppercase'

const FRAME =
  'group block overflow-hidden rounded-panel border border-rule bg-ink-raised transition-colors duration-150 hover:border-rule-bright'

/**
 * A work of the week: its picture — the episode's own where there is one —
 * its day and hour, and what airs: an episode by its code and title, several
 * of an evening as one, a film by what comes out, with no hour, which a
 * release has none of. A series beginning, or coming back for a season, says
 * so on the picture.
 */
function WeekFrame({ frame, work }: { frame: Frame; work?: MediaItem }) {
  const { t, locale } = useI18n()
  const [first] = frame.episodes
  const image = first?.image ?? (work ? backdrop(work) : undefined)
  const veiled = useVeiled(work ?? { id: '' })
  const when = first ? airTime(first) : undefined
  const time = when?.moment ? fmt.clock(when.moment.toISOString(), locale) : undefined
  const several = frame.episodes.length > 1
  const opens = first && first.seasonNumber > 0 && first.episodeNumber === 1
  const to = !first
    ? `/work/${frame.workId}`
    : several
      ? `/work/${frame.workId}/season/${first.seasonNumber}`
      : `/work/${frame.workId}/season/${first.seasonNumber}/episode/${first.episodeNumber}`

  return (
    <Link to={to} className={FRAME}>
      <div className="relative aspect-video overflow-hidden bg-ink-high">
        {image ? (
          <Artwork url={image} role="still" alt="" className={cn('size-full object-cover', veiled && VEILED)} />
        ) : (
          <div className="grid size-full place-items-center">
            <Glyph name={first ? 'tv' : 'film'} className="size-5 text-bone-faint" />
          </div>
        )}
        {veiled && image ? <Veil id={frame.workId} shows={false} /> : null}
        <span className={STAMP}>{[frameDay(frame.day, locale), time].filter(Boolean).join(' · ')}</span>
        {opens ? (
          <Chip tone="accent" className="absolute bottom-1.5 left-1.5 bg-ink/95">
            {first.seasonNumber === 1 ? t.seasons.badges.newSeries : t.seasons.badges.season(first.seasonNumber)}
          </Chip>
        ) : null}
      </div>
      <div className="space-y-0.5 p-3">
        <p className="truncate text-sm font-medium text-bone transition-colors duration-150 group-hover:text-vermillion">
          {work?.title ?? '—'}
        </p>
        {first ? (
          <p className="truncate text-xs text-bone-faint">
            <span className="font-mono">{spanCode(frame.episodes)}</span>
            {' · '}
            {[
              several ? t.work.episodeCount(frame.episodes.length) : undefined,
              frame.later ? t.home.laterThisWeek(frame.later) : undefined,
              several || frame.later ? undefined : episodeName(first.title, first.episodeNumber, t.episode.untitled),
            ]
              .filter(Boolean)
              .join(' · ')}
          </p>
        ) : (
          <p className="flex min-w-0 items-center gap-1.5 text-xs text-bone-faint">
            <Glyph name="film" className="size-3" />
            <span className="truncate">{frame.release?.releaseTypes.map((type) => t.calendar.releaseType[type]).join(' · ')}</span>
          </p>
        )}
      </div>
    </Link>
  )
}

function HomeSkeleton() {
  return (
    <div className="pb-8">
      <div className="mx-[calc(50%-50vw)] h-[30rem] w-screen sm:h-[34rem] lg:h-[30rem]">
        <Skeleton className="size-full rounded-none" />
      </div>
      <div className="mt-16 space-y-4">
        <Skeleton className="h-7 w-40" />
        <PosterShelf>
          {Array.from({ length: 6 }, (_, index) => (
            <div key={index} aria-hidden className="space-y-2.5">
              <Skeleton className="aspect-2/3 w-full" />
              <Skeleton className="h-4 w-3/4" />
            </div>
          ))}
        </PosterShelf>
      </div>
    </div>
  )
}

/**
 * The catalogue before anything is in it: what this server is for, and the
 * three things that fill it, said once, on the page a first visit lands on.
 * Whoever may write is pointed at the screens; a reader is told who does.
 */
function FirstVisit() {
  const { t } = useI18n()
  const me = useMe()
  const writes = me.data?.canWrite === true
  const administers = me.data?.isAdmin === true
  const steps = [
    writes
      ? null
      : {
          key: 'signIn',
          title: t.home.first.signIn,
          body: t.home.first.signInHint,
          to: '/login',
          label: t.home.first.signInAction,
        },
    {
      key: 'import',
      title: t.home.first.import,
      body: t.home.first.importHint,
      to: writes ? '/admin/discover' : undefined,
      label: t.home.first.importAction,
    },
    {
      key: 'connect',
      title: t.home.first.connect,
      body: t.home.first.connectHint,
      // The allowlist is the administrator's; a writer who is not one is
      // told what to do, not where.
      to: administers ? '/admin/clients' : undefined,
      label: t.home.first.connectAction,
    },
  ].filter((step) => step !== null)

  return (
    <div className="pt-16 pb-12">
      <header className="rise mx-auto max-w-2xl text-center">
        <Glyph name="reel" className="mx-auto size-10 text-vermillion" />
        <h1 className="mt-5 font-display text-3xl font-medium text-bone sm:text-4xl">{t.home.first.title}</h1>
        <p className="mt-3 text-sm leading-relaxed text-bone-dim">{t.home.first.lead}</p>
      </header>
      {/* Who is looking decides the steps; until that is known, none are
          shown rather than shown and renumbered. */}
      {me.isPending ? null : (
      <ol className="stagger mx-auto mt-10 grid max-w-4xl gap-4 sm:grid-cols-3">
        {steps.map((step, index) => (
          <li key={step.key} className="plate flex flex-col gap-2 rounded-panel border border-rule bg-ink-raised p-5">
            <span className="font-mono text-xs text-vermillion tabular-nums">{String(index + 1).padStart(2, '0')}</span>
            <h2 className="font-display text-lg text-bone">{step.title}</h2>
            <p className="text-sm leading-relaxed text-bone-dim">{step.body}</p>
            {step.to ? (
              <Link
                to={step.to}
                className="mt-auto inline-flex min-h-11 items-center gap-1.5 pt-2 text-sm text-vermillion underline-offset-4 hover:underline"
              >
                {step.label}
                <Glyph name="chevronRight" className="size-3.5" />
              </Link>
            ) : null}
          </li>
        ))}
      </ol>
      )}
      {writes ? (
        <p className="mx-auto mt-8 max-w-2xl text-center text-xs text-bone-faint">
          {t.home.first.docs}{' '}
          <a href="/api/docs" className="underline underline-offset-2 transition-colors duration-150 hover:text-bone">
            /api/docs
          </a>
        </p>
      ) : null}
    </div>
  )
}
