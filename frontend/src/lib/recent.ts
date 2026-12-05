/**
 * The works opened lately, kept in this browser alone.
 *
 * A shortcut, not a record: a shelf's worth, in localStorage, sent nowhere.
 * What was watched is a tracker's business; this is only what was looked at,
 * on this device, so the next visit can pick up where the last one left off.
 */

import { useSyncExternalStore } from 'react'

import { headlineRating, poster } from './media'
import type { MediaItem, MediaKind, Rating } from './types'

export const RECENT_KEY = 'ams.recent'
/** How many are kept: a shelf's worth. */
const KEPT = 12

/** What a card needs of a work, and when it was opened. */
export interface Recent {
  id: string
  title: string
  kind: MediaKind
  year?: number
  poster?: string
  rating?: Rating
  /**
   * What veils the poster of a work for adults (see `forAdults`): the
   * catalogue's mark and the work's age rating, so the shelf veils it as
   * every other row does. Said only when there is something to say; an
   * entry kept before they were is read as a work for anyone until the work
   * is opened again.
   */
  isAdult?: boolean
  contentRating?: string
  at: number
}

const EMPTY: Recent[] = []
let held: Recent[] | undefined
const listeners = new Set<() => void>()

function isRecent(value: unknown): value is Recent {
  if (!value || typeof value !== 'object') return false
  const entry = value as Record<string, unknown>
  return (
    typeof entry.id === 'string' &&
    typeof entry.title === 'string' &&
    (entry.kind === 'series' || entry.kind === 'movie') &&
    // Read as the work's own fields are: a rating that is not words would
    // throw where the veil reads it, on the home page.
    (entry.isAdult === undefined || typeof entry.isAdult === 'boolean') &&
    (entry.contentRating === undefined || typeof entry.contentRating === 'string')
  )
}

function read(): Recent[] {
  if (held) return held
  try {
    const raw = localStorage.getItem(RECENT_KEY)
    const parsed: unknown = raw ? JSON.parse(raw) : []
    held = Array.isArray(parsed) && parsed.length ? parsed.filter(isRecent) : EMPTY
  } catch {
    held = EMPTY
  }
  return held
}

function write(next: Recent[]) {
  held = next.length ? next : EMPTY
  try {
    if (next.length) localStorage.setItem(RECENT_KEY, JSON.stringify(next))
    else localStorage.removeItem(RECENT_KEY)
  } catch {
    // Kept for this visit only.
  }
  for (const listener of listeners) listener()
}

function subscribe(listener: () => void) {
  listeners.add(listener)
  // Another tab's doing reaches this one too.
  const onStorage = (event: StorageEvent) => {
    if (event.key === null || event.key === RECENT_KEY) {
      held = undefined
      listener()
    }
  }
  window.addEventListener('storage', onStorage)
  return () => {
    listeners.delete(listener)
    window.removeEventListener('storage', onStorage)
  }
}

/** Note that a work was opened: to the front of the shelf, once. */
export function remember(item: MediaItem) {
  const entry: Recent = {
    id: item.id,
    title: item.title,
    kind: item.kind,
    year: item.year,
    poster: poster(item),
    rating: headlineRating(item.ratings),
    isAdult: item.isAdult || undefined,
    contentRating: item.contentRating ?? undefined,
    at: Date.now(),
  }
  write([entry, ...read().filter((recent) => recent.id !== item.id)].slice(0, KEPT))
}

/**
 * A page's way of noting the work it shows: once each time a work is opened
 * on it, not again when the same work is only read anew.
 *
 * A session that ends clears the shelf, then resets every answer, and the
 * page still up asks for its work again, as whoever is left. Signing out
 * from a work's page, that answer could land before the sign-in page was
 * drawn, and put back on the shelf the work the session's end had just
 * taken off it.
 */
export function opening(): (item: MediaItem) => void {
  let noted: string | undefined
  return (item) => {
    if (item.id === noted) return
    noted = item.id
    remember(item)
  }
}

/** The shelf, cleared. */
export function forget() {
  write([])
}

/** What was opened lately, newest first; empty where nothing can be read. */
export function useRecent(): Recent[] {
  return useSyncExternalStore(subscribe, read, () => EMPTY)
}
