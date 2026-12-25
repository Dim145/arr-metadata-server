/**
 * Who made the work, in one section: who is in it, each beside the character
 * they play, then — opened out when asked for — everybody behind the camera.
 *
 * They were three: the cast, the characters and the crew, one under the
 * other. The first two said the same names twice, and the three together
 * stood between a series' synopsis and its seasons.
 *
 * Which of the two leads is the work's to say. Where the characters are
 * voiced in more than one language it is drawn, and a reader knows Frieren's
 * face rather than Atsumi Tanezaki's: the characters come first, each with
 * who plays it and who dubs it. Everywhere else the performers do, as a bill
 * has them, each with the way to the characters they play — several, for a
 * voice of *The Simpsons*. Whoever the first list leaves out — a character
 * nobody is credited for, a performer whose character no source lists —
 * closes it, so that nobody is said twice and nobody is lost.
 */

import { Fragment, useState, type ReactNode } from 'react'
import { Link } from 'react-router'

import { Artwork } from '../../components/media'
import { Glyph, SectionTitle, Select } from '../../components/ui'
import { characterPath, dubsOf, firstDub, performerOf } from '../../lib/characters'
import { cn } from '../../lib/cn'
import { useI18n } from '../../lib/i18n'
import { jobLabel, languageName } from '../../lib/labels'
import { cast, crewByDepartment, crewLines, type Department } from '../../lib/media'
import type { CharacterCredit, Credit, MediaItem } from '../../lib/types'
import { CharacterRow, langOf } from './characters'
import { Fold } from './fold'
import { SECTION_MARGIN } from './record'

/**
 * One person in a line of names: a way to the rest of their work here — their
 * own page where the caller gives it, else the catalogue narrowed to them
 * where TMDB knows them.
 */
export interface Named {
  name: string
  tmdbId?: number
  to?: string
}

/**
 * Names in a line, as the reader's language joins them — "A, B and C" — each
 * a way to everything the catalogue holds with that person in it.
 */
export function People({ people }: { people: Named[] }) {
  const { t, locale } = useI18n()
  // The names as the language joins them, one part a name and one a joint,
  // the names in the order they were given.
  const parts = new Intl.ListFormat(locale, { type: 'conjunction' }).formatToParts(people.map((p) => p.name))
  const names = parts.flatMap((part, index) => (part.type === 'element' ? [index] : []))

  return (
    <>
      {parts.map((part, index) => {
        if (part.type !== 'element') return <Fragment key={index}>{part.value}</Fragment>
        const person = people[names.indexOf(index)]
        const to = person?.to ?? (person?.tmdbId ? `/browse?person=${person.tmdbId}` : undefined)
        return person && to ? (
          <Link
            key={index}
            to={to}
            aria-label={t.work.withPerson(person.name)}
            title={t.work.withPerson(person.name)}
            className="underline decoration-rule-bright underline-offset-4 transition-colors duration-150 hover:text-vermillion hover:decoration-vermillion"
          >
            {part.value}
          </Link>
        ) : (
          <Fragment key={index}>{part.value}</Fragment>
        )
      })}
    </>
  )
}

/**
 * The page of whoever a credit names: by TMDB's id, as it always was, or by
 * the record it is filed under where TMDB knows them not.
 */
function personPage(credit: Credit, item: MediaItem): string | undefined {
  if (credit.tmdbPersonId) return `/person/${credit.tmdbPersonId}`
  const record = item.people?.byCredit?.[credit.id]?.personId
  return record ? `/people/${encodeURIComponent(record)}` : undefined
}

/** Whether anybody is known to be in the work: a performer, or a character. */
function hasCast(item: MediaItem): boolean {
  return cast(item.credits, 1).length > 0 || Boolean(item.characters?.length)
}

/** Whether the page has a section of who made the work. */
export function hasPeople(item: MediaItem): boolean {
  return hasCast(item) || crewShown(item)
}

/** What the section is called: for what it holds, both or either. */
export function peopleTitle(item: MediaItem, t: { work: { cast: string; crew: string; castAndCrew: string } }): string {
  if (!hasCast(item)) return t.work.crew
  return crewShown(item) ? t.work.castAndCrew : t.work.cast
}

/**
 * How many rows show before the rest are folded: two of them at the widest,
 * three on a tablet, six names on a phone, where each has a row of its own.
 */
const SHOWN = 6

export function CastAndCrew({ item }: { item: MediaItem }) {
  const { t, lang, locale } = useI18n()
  const c = t.character
  const [chosen, setChosen] = useState<string>()
  if (!hasPeople(item)) return null

  const characters = item.characters ?? []
  const credits = cast(item.credits)
  const named = (language: string) => languageName(language, locale) ?? language
  const dubs = dubsOf(characters, item.originalLanguage, lang, named)
  const dub = chosen && dubs.includes(chosen) ? chosen : firstDub(dubs, item.originalLanguage, lang)
  const drawn = dubs.length > 0

  const character = (one: CharacterCredit) => {
    const performer = performerOf(one, item.credits ?? [])
    return (
      <CharacterRow
        key={`character-${one.character.id || one.character.name}`}
        one={one}
        performer={performer}
        performerPage={performer ? personPage(performer, item) : undefined}
        dub={dub}
        dubName={dub ? named(dub) : undefined}
        nativeLang={langOf(item.originalLanguage)}
      />
    )
  }
  const performer = (credit: Credit, plays: CharacterCredit[]) => (
    <PerformerRow key={`credit-${credit.id}`} credit={credit} plays={plays} page={personPage(credit, item)} />
  )

  const playedBy = (credit: Credit) => characters.filter((one) => one.creditId === credit.id)
  const shown = new Set(credits.map((credit) => credit.id))
  const rows: ReactNode[] = drawn
    ? [
        ...characters.map(character),
        ...credits.filter((credit) => !playedBy(credit).length).map((credit) => performer(credit, [])),
      ]
    : [
        ...credits.map((credit) => performer(credit, playedBy(credit))),
        ...characters.filter((one) => !one.creditId || !shown.has(one.creditId)).map(character),
      ]
  const grid = 'grid gap-x-8 gap-y-5 sm:grid-cols-2 xl:grid-cols-3'

  return (
    <section id="cast" className={SECTION_MARGIN}>
      <SectionTitle
        action={
          dubs.length > 1 ? (
            // On a phone the word gives way to the heading, and stays for
            // whoever hears the page: the list says a language.
            <label className="flex shrink-0 items-center gap-2 text-xs text-bone-faint">
              <span className="max-sm:sr-only">{c.dub}</span>
              <Select value={dub} onChange={(event) => setChosen(event.target.value)} className="min-h-9 w-auto text-sm">
                {dubs.map((language) => (
                  <option key={language} value={language}>
                    {named(language)}
                  </option>
                ))}
              </Select>
            </label>
          ) : null
        }
      >
        {peopleTitle(item, t)}
      </SectionTitle>
      {rows.length ? (
        <>
          <ul className={cn('stagger', grid)}>{rows.slice(0, SHOWN)}</ul>
          {rows.length > SHOWN ? (
            <Fold label={t.work.wholeCast(rows.length)} className="mt-6">
              <ul className={cn('stagger mt-5', grid)}>{rows.slice(SHOWN)}</ul>
            </Fold>
          ) : null}
        </>
      ) : null}
      <Crew item={item} folded={rows.length > 0} />
    </section>
  )
}

/**
 * One performer: their portrait, their name, and whom they play — each
 * character the way to its own page where a source lists it, else the name
 * the credit gives.
 *
 * Circles rather than rectangles: a rectangular head-crop beside a page full
 * of posters reads as a poster that failed to load. The name's link reaches
 * over the whole row, as it did when the row was one link; the characters'
 * stand above it, each its own.
 */
function PerformerRow({ credit, plays, page }: { credit: Credit; plays: CharacterCredit[]; page: string | undefined }) {
  const { t } = useI18n()
  const name = 'block truncate text-sm leading-6 font-medium text-bone'

  return (
    <li className="group relative flex min-w-0 items-center gap-3.5 rounded-card">
      {credit.image ? (
        <Artwork
          url={credit.image}
          role="headshot"
          // The name stands beside it: a second reading of it says nothing.
          alt={page ? '' : t.a11y.headshot(credit.personName)}
          className="size-14 shrink-0 rounded-full border border-rule object-cover"
        />
      ) : (
        <div className="grid size-14 shrink-0 place-items-center rounded-full border border-rule bg-ink-high">
          <Glyph name="user" className="size-5 text-bone-faint" />
        </div>
      )}
      <div className="min-w-0 flex-1">
        {page ? (
          <Link
            to={page}
            className={cn(
              name,
              'transition-colors duration-150 group-hover:text-vermillion after:absolute after:inset-0 after:rounded-card',
            )}
          >
            {credit.personName}
          </Link>
        ) : (
          <p className={name}>{credit.personName}</p>
        )}
        {plays.length ? (
          <p className="text-sm leading-6 text-bone-faint">
            {plays.map((one, index) => (
              <Fragment key={one.character.id || one.character.name}>
                {index ? ', ' : null}
                {one.character.id ? (
                  <Link
                    to={characterPath(one.character.id)}
                    className="relative z-10 underline decoration-rule-bright underline-offset-4 transition-colors duration-150 hover:text-vermillion hover:decoration-vermillion"
                  >
                    {one.character.name}
                  </Link>
                ) : (
                  one.character.name
                )}
              </Fragment>
            ))}
          </p>
        ) : credit.characterName ? (
          <p className="truncate text-sm text-bone-faint">{credit.characterName}</p>
        ) : null}
      </div>
    </li>
  )
}

/** How many departments of the crew stand open before the rest are folded, where nobody else is in the section. */
const SHOWN_DEPARTMENTS = 3

/**
 * Everybody behind the camera, a department at a time — directing, writing,
 * production, then music, camera, editing and the rest, as TMDB's crew is
 * kept, the most telling jobs first — each job once with everybody who did
 * it, each name the way to that person's page.
 *
 * Folded under the cast, who made it being said by the synopsis already for
 * the jobs a reader looks for; found by the browser's search all the same.
 * With no cast above it, the first departments stand open.
 */
function Crew({ item, folded }: { item: MediaItem; folded: boolean }) {
  const { t, lang } = useI18n()
  const departments = crewByDepartment(item.credits)
  if (!crewShown(item, departments)) return null

  // Everybody once, however many jobs they did.
  const everybody = new Set(departments.flatMap((d) => d.jobs.flatMap((j) => j.people.map((p) => p.personName)))).size
  const named = (credit: Credit): Named => ({
    name: credit.personName,
    tmdbId: credit.tmdbPersonId ?? undefined,
    to: personPage(credit, item),
  })
  const Heading = folded ? 'h4' : 'h3'
  const block = (department: Department) => (
    <div key={department.department} className="min-w-0">
      <Heading className="label">{t.work.departments[department.department] ?? department.department}</Heading>
      <dl className="mt-2 space-y-2.5">
        {crewLines(department.jobs, (job) => jobLabel(job, lang)).map((line) => (
          <div key={line.label}>
            <dt className="text-xs text-bone-faint">{line.label}</dt>
            <dd className="mt-0.5 text-sm text-bone">
              <People people={line.people.map(named)} />
            </dd>
          </div>
        ))}
      </dl>
    </div>
  )
  const grid = 'grid gap-x-8 gap-y-7 sm:grid-cols-2 xl:grid-cols-3'

  if (folded) {
    return (
      <Fold label={t.work.wholeCrew(everybody)} className="mt-3">
        <div id="crew" className={cn('mt-10', SECTION_MARGIN)}>
          <h3 className="font-display text-xl text-bone">{t.work.crew}</h3>
          <p className="mt-1 mb-5 text-xs text-bone-faint">{t.work.crewLead}</p>
          <div className={grid}>{departments.map(block)}</div>
        </div>
      </Fold>
    )
  }

  const rest = departments.slice(SHOWN_DEPARTMENTS)
  return (
    <>
      <p className="-mt-3 mb-5 text-xs text-bone-faint">{t.work.crewLead}</p>
      <div className={grid}>{departments.slice(0, SHOWN_DEPARTMENTS).map(block)}</div>
      {rest.length ? (
        <Fold label={t.work.wholeCrew(everybody)} className="mt-6">
          <div className={cn('mt-5', grid)}>{rest.map(block)}</div>
        </Fold>
      ) : null}
    </>
  )
}

/**
 * Whether the crew is listed at all: somebody beyond the directors, writers
 * and producers, or more jobs than the synopsis names.
 */
function crewShown(item: MediaItem, departments: Department[] = crewByDepartment(item.credits)): boolean {
  const jobs = departments.reduce((n, department) => n + department.jobs.length, 0)
  return departments.length > 0 && ((item.credits ?? []).some((c) => c.creditType === 'crew') || jobs > 6)
}
