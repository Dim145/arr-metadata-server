/**
 * A character of a work, in the section of who is in it (`people.tsx`): its
 * picture, what it is to the work — a lead, one beside them, one in the
 * background — who plays it, and who voices it in the dub the reader chose;
 * the way to its own page, where every work of the catalogue it is in is
 * listed.
 *
 * Who plays a character is the credit the server names among the work's
 * own; one a lock hides is no performer to show, and the character says its
 * performer is unknown. The original voice is not said twice where it is
 * the performer already.
 */

import { Link } from 'react-router'

import { Artwork } from '../../components/media'
import { Glyph } from '../../components/ui'
import { characterPath, voicesIn } from '../../lib/characters'
import { useI18n } from '../../lib/i18n'
import type { CharacterCredit, Credit } from '../../lib/types'

/** The language a name in a work's own script is in, as a page's `lang` takes it: two letters where it has them. */
export function langOf(code: string | null | undefined): string | undefined {
  const base = code?.trim().toLowerCase().split(/[-_,]/)[0]
  if (!base) return undefined
  try {
    return new Intl.Locale(base).language
  } catch {
    return undefined
  }
}

export function CharacterRow({
  one,
  performer,
  performerPage,
  dub,
  dubName,
  nativeLang,
}: {
  one: CharacterCredit
  performer: Credit | undefined
  /** Whoever plays it: the way to their page, where they have one. */
  performerPage: string | undefined
  dub: string | undefined
  dubName: string | undefined
  nativeLang: string | undefined
}) {
  const { t } = useI18n()
  const c = t.character
  const { character } = one
  const voices = voicesIn(one, dub, performer)

  // Decorative: its name, the way to its page, stands beside it.
  const picture = character.image ? (
    <Artwork
      url={character.image}
      role="headshot"
      alt=""
      className="h-[4.5rem] w-12 shrink-0 rounded-card border border-rule object-cover"
    />
  ) : (
    <div className="grid h-[4.5rem] w-12 shrink-0 place-items-center rounded-card border border-rule bg-ink-high">
      <Glyph name="user" className="size-4 text-bone-faint" />
    </div>
  )

  return (
    <li className="flex min-w-0 items-start gap-3.5">
      {picture}
      <div className="min-w-0">
        <p className="flex flex-wrap items-baseline gap-x-2 text-sm font-medium text-bone">
          {character.id ? (
            <Link
              to={characterPath(character.id)}
              className="underline decoration-rule-bright underline-offset-4 transition-colors duration-150 hover:text-vermillion hover:decoration-vermillion"
            >
              {character.name}
            </Link>
          ) : (
            character.name
          )}
          {one.role ? <span className="label text-bone-faint">{c.roles[one.role] ?? one.role}</span> : null}
        </p>
        {character.nativeName && character.nativeName !== character.name ? (
          <p lang={nativeLang} className="truncate text-xs text-bone-faint">
            {character.nativeName}
          </p>
        ) : null}
        {performer ? (
          <p className="mt-0.5 text-sm text-bone-dim">
            {/* Said to whoever hears the page; seen, a name under a
                character's is whose it is. */}
            <span className="sr-only">{c.performer} </span>
            {performerPage ? (
              <Link to={performerPage} className="transition-colors duration-150 hover:text-vermillion">
                {performer.personName}
              </Link>
            ) : (
              performer.personName
            )}
          </p>
        ) : (
          <p className="mt-0.5 text-xs text-bone-faint italic">{c.performerUnknown}</p>
        )}
        {voices.length && dubName ? (
          <p className="text-xs text-bone-dim">
            <span className="label mr-1.5">{c.voice(dubName)}</span>
            {voices.map((voice) => voice.name).join(', ')}
          </p>
        ) : null}
      </div>
    </li>
  )
}
