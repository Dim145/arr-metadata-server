/**
 * Where else a work's page leads: its own site, its dates in a calendar app,
 * and the work beside another.
 *
 * Three words in a row under the title of a wide screen, where there is room
 * for them. On a phone they took two lines of the first screen, above the
 * synopsis the page was opened for: there they are behind the last cell of
 * the bar along its foot.
 */

import { Link } from 'react-router'

import { ExternalLink } from '../../components/elsewhere'
import { Glyph, MENU_ITEM } from '../../components/ui'
import { feeds, webcal } from '../../lib/feeds'
import { useMe } from '../../lib/hooks'
import { useI18n } from '../../lib/i18n'
import { providerName } from '../../lib/labels'
import { isWebAddress, onFankaiWiki } from '../../lib/links'
import type { MediaItem } from '../../lib/types'

const PILL =
  'inline-flex min-h-11 items-center gap-1.5 rounded-full px-3 text-sm text-bone-dim transition-colors duration-150 hover:bg-ink-high hover:text-bone'

export function Ways({ item, menu = false, onDone }: { item: MediaItem; menu?: boolean; onDone?: () => void }) {
  const { t, lang } = useI18n()
  const me = useMe()
  // A calendar app carries no credential, so the subscription is offered only
  // where the catalogue is open — and only for a work with a date to give.
  const subscribable =
    me.data?.publicBrowse === true &&
    (item.kind === 'series' || Boolean(item.inCinemas || item.digitalRelease || item.physicalRelease))
  const shape = menu ? MENU_ITEM : PILL
  // A Fan-Kai's is its page on the wiki, and says so.
  const site = item.homepage && onFankaiWiki(item.homepage) ? providerName('fankaiwiki') : t.work.homepage

  return (
    <>
      {item.homepage && !menu ? (
        <ExternalLink href={item.homepage} className="min-h-11 px-3 text-sm text-bone-dim">
          {site}
        </ExternalLink>
      ) : null}
      {/* In the panel, its glyph before its name as every row's is. */}
      {item.homepage && menu && isWebAddress(item.homepage) ? (
        <a href={item.homepage} target="_blank" rel="noreferrer" onClick={onDone} className={shape}>
          <Glyph name="external" className="size-4" />
          {site}
          <span className="sr-only"> {t.elsewhere.newTab}</span>
        </a>
      ) : null}
      {/* The work's dates as a subscription a calendar app keeps current: its
          episodes as they air, or a film's release day. */}
      {subscribable ? (
        <a href={webcal(feeds.work(item.id, lang))} title={t.feeds.workHint} onClick={onDone} className={shape}>
          <Glyph name="rss" className="size-4" />
          {t.feeds.work}
        </a>
      ) : null}
      {/* Another work beside this one: the scores, the seasons, the people
          they share. */}
      <Link to={`/compare?a=${encodeURIComponent(item.id)}`} onClick={onDone} className={shape}>
        <Glyph name="compare" className="size-4" />
        {t.compare.withAnother}
      </Link>
    </>
  )
}
