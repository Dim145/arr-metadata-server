/**
 * The top of a work's page: its backdrop, its poster, its name, its year and
 * what airs next — and what can be done from there.
 */

import { useQuery } from '@tanstack/react-query'
import { useEffect, useRef, useState } from 'react'
import { Link } from 'react-router'

import { Artwork, Placeholder, Score, VEILED, Veil, useVeiled } from '../../components/media'
import { ShareButton } from '../../components/Share'
import { Button, Chip, Genre, Glyph, Provenance } from '../../components/ui'
import { api } from '../../lib/api'
import { cn } from '../../lib/cn'
import { genrePath, networkPath, yearPath } from '../../lib/facets'
import * as fmt from '../../lib/format'
import { useMe } from '../../lib/hooks'
import { useI18n } from '../../lib/i18n'
import { listedGenres, providerName } from '../../lib/labels'
import { airTime, airsWhen, backdrop, episodeCode, episodeName, episodesOf, hasAired, headlineRating, nextEpisode, poster, seasonName } from '../../lib/media'
import { releaseDay, releasedNotAired } from '../../lib/platforms'
import { countryName } from '../../lib/releases'
import { around, formatDay } from '../../lib/seasons'
import { POSTER } from '../../lib/transitions'
import type { CuratedLists, MediaItem } from '../../lib/types'
import { ratedIn } from './record'
import { Ways } from './ways'

export function Plate({ item, region, onTrailer }: { item: MediaItem; region: string; onTrailer: () => void }) {
  const { t, locale } = useI18n()
  const me = useMe()
  // The selections this work is part of: the public ones, and for whoever
  // maintains them the private ones too.
  const inLists = useQuery({
    queryKey: ['work-lists', item.id],
    queryFn: () => api.get<CuratedLists>(`/items/${item.id}/lists`),
    staleTime: 60_000,
  })
  const art = backdrop(item)
  const sheet = poster(item)
  const rating = headlineRating(item.ratings)
  const maker = item.network ?? item.studio
  const rated = ratedIn(item, region)
  // A work for adults keeps its pictures veiled until the reader asks.
  const veiled = useVeiled(item)
  // What AniList calls the entry, where it says more than series or film.
  const format =
    item.format && !(item.kind === 'series' && item.format === 'TV') && !(item.kind === 'movie' && item.format === 'MOVIE')
      ? (t.work.format[item.format] ?? item.format)
      : undefined

  return (
    <header className="relative mx-[calc(50%-50vw)] w-screen">
      <div className="dissolve relative h-56 overflow-hidden sm:h-72 lg:h-[24rem]">
        {art ? (
          <Artwork
            url={art}
            role="backdrop"
            eager
            alt=""
            aria-hidden
            fetchPriority="high"
            className={cn('fade-in size-full object-cover object-top', veiled && VEILED)}
          />
        ) : (
          <div className="size-full bg-ink-raised" />
        )}
        {/* Gradients, not a blur: the text needs a seat, and frosting the
            whole strip would cost a compositor pass on every scrolled frame.
            The ink keeps to where the text is, as on the front page. */}
        <div className="wash-plate absolute inset-0" />
      </div>

      <div className="mx-auto max-w-7xl px-4 sm:px-6">
        {/* On a phone the title stands beside the poster and the rest runs
            under both: one above the other they were a screen before the
            synopsis. Wider, everything is in the poster's column of text, the
            two standing on one line — the first row taking up what is left. */}
        <div className="relative -mt-24 grid grid-cols-[auto_minmax(0,1fr)] gap-x-4 sm:-mt-28 sm:grid-rows-[1fr_auto] sm:gap-x-6 lg:-mt-48">
          {/* Named for the view transition: the card that was opened travels
              onto this box. No entrance of its own, then — an arrival drawn
              twice is drawn wrong. A veiled poster is clipped to its frame,
              whose blur would otherwise spill past the edge. */}
          <div
            className={cn(
              'relative w-28 self-start sm:row-span-2 sm:w-40 sm:self-end lg:w-48',
              veiled && 'overflow-hidden rounded-plate',
            )}
            data-travels={POSTER}
            style={{ viewTransitionName: POSTER }}
          >
            {sheet ? (
              <Artwork
                url={sheet}
                role="poster"
                eager
                alt={t.a11y.poster(item.title)}
                className={cn(
                  'aspect-2/3 w-full rounded-plate border border-rule-bright object-cover shadow-[var(--shadow-plate)]',
                  veiled && VEILED,
                )}
                fallback={
                  <Placeholder
                    title={item.title}
                    kind={item.kind}
                    label={t.a11y.poster(item.title)}
                    className="aspect-2/3 w-full rounded-plate border border-rule-bright shadow-[var(--shadow-plate)]"
                  />
                }
              />
            ) : (
              <Placeholder
                title={item.title}
                kind={item.kind}
                label={t.a11y.poster(item.title)}
                className="aspect-2/3 w-full rounded-plate border border-rule"
              />
            )}
            {veiled && (sheet || art) ? <Veil id={item.id} button /> : null}
          </div>

          {/* A container, so the title's size follows this column's width
              (`text-plate`, in `cqi`) rather than the window's: beside a
              poster on a tablet the column is half the screen. On a phone it
              starts no higher than the picture's last line, however long the
              title: it grows downwards, past the poster, not over the art. */}
          <div
            className="strike @container min-w-0 self-end pb-1 max-sm:pt-16 sm:pb-0"
            style={{ animationDelay: '70ms' }}
          >
            <div className="mb-2 flex flex-wrap items-center gap-2">
              {/* On a phone it is the one that touches the picture, where the
                  veil is thinnest: some ground of its own. */}
              <Chip tone="accent" className="max-sm:bg-ink/60">
                <Glyph name={item.kind === 'series' ? 'tv' : 'film'} className="size-3" />
                {item.kind === 'series' ? t.home.kindSeries : t.home.kindFilm}
              </Chip>
              {item.isManual ? <Provenance manual label={t.work.manualEntry} /> : null}
              {format ? <Chip>{format}</Chip> : null}
              {rated ? (
                <Chip>
                  {/* The reader's country's, else the record's own with the
                      country it is of. */}
                  <span aria-hidden>
                    {rated.certification}
                    {rated.country && rated.country !== region ? ` · ${rated.country}` : ''}
                  </span>
                  <span className="sr-only">
                    {rated.country
                      ? t.work.ratedIn(rated.certification, countryName(rated.country, locale))
                      : rated.certification}
                  </span>
                </Chip>
              ) : null}
            </div>

            {/* Title and year at one size, told apart by weight — the move every
                one of the reference catalogues makes, and it costs nothing. */}
            <h1
              className={cn(
                'font-display text-plate leading-[1.08] text-bone',
                // Six lines of a light novel's title, at that size.
                item.title.length > 36 && 'max-sm:text-2xl',
              )}
            >
              <span className="font-medium">{item.title}</span>
              {item.year ? (
                <Link
                  to={yearPath(item.year)}
                  className="ml-3 font-normal text-bone-dim opacity-80 transition-opacity duration-150 hover:opacity-100"
                  aria-label={t.work.sameYear(item.year)}
                >
                  {item.year}
                </Link>
              ) : null}
            </h1>
          </div>

          <div className="strike col-span-2 min-w-0 pb-1 sm:col-span-1 sm:col-start-2" style={{ animationDelay: '70ms' }}>
            {item.originalTitle && item.originalTitle !== item.title ? (
              <p className="mt-1.5 text-sm text-bone-faint italic">{item.originalTitle}</p>
            ) : null}

            {item.tagline ? (
              <p className="mt-2.5 max-w-[60ch] font-display text-base leading-snug text-bone-dim sm:text-lg">
                {item.tagline}
              </p>
            ) : null}

            <div className="mt-4 flex flex-wrap items-center gap-x-5 gap-y-3">
              {rating?.value ? (
                <div className="flex items-center gap-3">
                  <Score
                    value={rating.value}
                    votes={rating.votes}
                    source={providerName(rating.source)}
                    size="md"
                  />
                  {/* Whose figure it is. One number with no name beside it read
                      as the catalogue's own verdict, and it moves between
                      sources as they are switched on. */}
                  <div className="leading-tight">
                    <p aria-hidden className="label">
                      {providerName(rating.source)}
                    </p>
                    {rating.votes ? (
                      <p className="mt-1 font-mono text-caption text-bone-faint tabular-nums">
                        {t.work.votes(fmt.count(rating.votes, locale), rating.votes)}
                      </p>
                    ) : null}
                  </div>
                </div>
              ) : null}

              <div className="flex flex-wrap items-center gap-x-4 gap-y-2 text-sm text-bone-dim">
                {fmt.runtime(item.runtime, locale) ? (
                  <span>{fmt.runtime(item.runtime, locale)}</span>
                ) : null}
                {maker ? (
                  <Link
                    to={networkPath(maker)}
                    className="underline decoration-rule-bright underline-offset-4 transition-colors duration-150 hover:text-bone hover:decoration-bone-faint"
                  >
                    {maker}
                  </Link>
                ) : null}
                {/* Each to its own page: a series' "Action & Adventure" is the
                    two genres it stands for, as the catalogue files them. */}
                {listedGenres(item.genres)
                  .slice(0, 4)
                  .map((genre) => (
                    <Genre key={genre} name={genre} to={genrePath(genre)} />
                  ))}
              </div>
            </div>

            {item.kind === 'series' && item.status !== 'ended' ? <NextUp item={item} /> : null}

            <div
              className={cn(
                'mt-5 flex flex-wrap items-center gap-2',
                // All of it but these two is along the foot of a phone.
                !item.themeMusic && !me.data?.canWrite && 'max-md:hidden',
              )}
            >
                {/* The trailer and the address are along the foot of a phone,
                    where the thumb is; up here they are for a wider screen. */}
                {item.trailerYoutubeId ? (
                  <Button onClick={onTrailer} className="max-md:hidden">
                    <Glyph name="play" className="size-4" />
                    {t.trailer.play}
                  </Button>
                ) : null}
                {item.themeMusic ? <ThemeMusic key={item.themeMusic} url={item.themeMusic} /> : null}
                {/* The address, handed on: the server's own preview of the
                    work travels with it wherever it lands. */}
                <span className="contents max-md:hidden">
                  <ShareButton item={item} />
                </span>
                {/* Along the foot of a phone too, behind the bar's last cell. */}
                <span className="contents max-md:hidden">
                  <Ways item={item} />
                </span>
                {me.data?.canWrite ? (
                  <Link
                    to={`/admin/catalogue/${item.id}`}
                    className="inline-flex min-h-11 items-center gap-1.5 rounded-full border border-brass-deep px-4 text-sm font-medium text-brass transition-colors duration-150 hover:bg-brass/10"
                  >
                    <Glyph name="pencil" className="size-3.5" />
                    {t.work.edit}
                  </Link>
                ) : null}
              </div>

            {inLists.data?.lists.length ? (
              <div className="mt-4 flex flex-wrap items-center gap-2">
                <span className="label">{t.lists.inLists}</span>
                {inLists.data.lists.map((list) => (
                  <Link
                    key={list.id}
                    to={`/lists/${list.slug}`}
                    className="inline-flex min-h-9 items-center rounded-full border border-rule px-3 text-sm text-bone transition-colors duration-150 hover:border-rule-bright hover:text-vermillion"
                  >
                    {list.name}
                  </Link>
                ))}
              </div>
            ) : null}
          </div>
        </div>
      </div>
    </header>
  )
}

/** A day in full, without its year while it is this year's: `Monday 12 October`. */
function dayInFull(day: string, locale: string): string {
  return formatDay(day, locale, {
    weekday: 'long',
    day: 'numeric',
    month: 'long',
    year: day.slice(0, 4) === String(new Date().getFullYear()) ? undefined : 'numeric',
  })
}

/**
 * What airs next, on the plate: the one line a running series is opened for,
 * read before anything scrolls. The code, the title, the day and how far off
 * it is, then how far the season it belongs to has got — counted as the
 * season's card counts it below, and worded as the season chart words it:
 * "2 of 8 aired" once the season is under way, "8 episodes" before it is.
 * A platform's day is the one its midnight opens, as the episode's page says
 * it; a network's, the reader's own. Nothing for a series that has ended, or
 * one with nothing announced.
 */
function NextUp({ item }: { item: MediaItem }) {
  const { t, locale } = useI18n()
  const next = nextEpisode(item)
  const when = next ? airTime(next) : undefined
  if (!next || !when) return null

  const episodes = episodesOf(item, next.seasonNumber)
  const aired = episodes.filter((e) => {
    const at = airTime(e)
    return at !== undefined && hasAired(at)
  }).length
  const released = releasedNotAired(item.network, when)
  const day = released ? releaseDay(when) : when.day
  // Tonight's by the hour; past that in days, then weeks, as the chart says
  // it. A platform's is a day, never hours.
  const distance =
    !released && when.moment && day === fmt.localDay(new Date()) ? airsWhen(when, locale) : around(day, locale)
  const season = seasonName(
    item.seasons?.find((s) => s.seasonNumber === next.seasonNumber)?.title,
    next.seasonNumber,
    t.work.season,
    item,
  )

  return (
    // A gap between the rows a phone wraps it into, as wide as the reach of
    // the targets in them.
    <p className="mt-4 flex flex-wrap items-center gap-x-3 gap-y-3 text-sm text-bone-dim">
      {/* The label inside the way to the episode: a link named for what it
          is, "Next episode: S05E03 · Title", not for a code alone. */}
      <Link
        to={`/work/${item.id}/season/${next.seasonNumber}/episode/${next.episodeNumber}`}
        className="hit group inline-flex min-h-8 min-w-0 items-center gap-2"
      >
        <span aria-hidden className="size-1.5 shrink-0 rounded-full bg-vermillion" />
        <span className="shrink-0 font-medium text-vermillion">{t.work.nextUp}</span>{' '}
        <span className="min-w-0 text-bone underline decoration-rule-bright underline-offset-4 transition-colors duration-150 group-hover:text-vermillion group-hover:decoration-vermillion">
          <span className="font-mono text-xs text-bone-faint">{episodeCode(next)}</span>
          {' · '}
          {episodeName(next.title, next.episodeNumber, t.episode.untitled)}
        </span>
      </Link>
      <span>{[dayInFull(day, locale), distance].filter(Boolean).join(' · ')}</span>
      <Link
        to={`/work/${item.id}/season/${next.seasonNumber}`}
        className="hit inline-flex min-h-8 items-center font-mono text-xs text-bone-faint tabular-nums underline decoration-rule-bright underline-offset-4 transition-colors duration-150 hover:text-bone hover:decoration-bone-faint"
      >
        <span className="sr-only">{season}, </span>
        {aired > 0 && aired < episodes.length
          ? t.work.airedOf(aired, episodes.length)
          : t.work.episodeCount(episodes.length)}
      </Link>
    </p>
  )
}

/**
 * The work's theme, played on demand: nothing is fetched until somebody
 * presses the button, and leaving the page stops it.
 */
function ThemeMusic({ url }: { url: string }) {
  const { t } = useI18n()
  const audio = useRef<HTMLAudioElement>(null)
  const [playing, setPlaying] = useState(false)
  const [failed, setFailed] = useState(false)

  useEffect(() => {
    const element = audio.current
    return () => element?.pause()
  }, [])

  return (
    <>
      {/* Unavailable, it says so in words: a disabled button shows no tooltip. */}
      <Button
        aria-pressed={failed ? undefined : playing}
        title={failed ? undefined : t.work.themeHint}
        disabled={failed}
        onClick={() => {
          const element = audio.current
          if (!element) return
          if (element.paused) {
            // A pause pressed before playback began rejects the play() it
            // interrupted: that is the reader's doing, not a broken file.
            element.play().catch((error: unknown) => {
              if (!(error instanceof DOMException && error.name === 'AbortError')) setFailed(true)
            })
          } else {
            element.pause()
          }
        }}
      >
        <Glyph name={failed ? 'alert' : playing ? 'pause' : 'play'} className="size-4" />
        {failed ? t.work.themeFailed : t.work.theme}
      </Button>
      {/* eslint-disable-next-line jsx-a11y/media-has-caption -- a theme tune, which no source captions */}
      <audio
        ref={audio}
        src={url}
        preload="none"
        onPlay={() => setPlaying(true)}
        onPause={() => setPlaying(false)}
        onEnded={() => setPlaying(false)}
        onError={() => {
          setPlaying(false)
          setFailed(true)
        }}
      />
    </>
  )
}
