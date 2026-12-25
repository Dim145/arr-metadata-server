import { describe, expect, it } from 'vitest'

import type { CalendarEntry } from './types'
import { framesOf, notYetShown, spanCode } from './week'

const airing = (workId: string, day: string, seasonNumber: number, episodeNumber: number) => ({
  day,
  entry: {
    kind: 'episode',
    workId,
    episode: { id: `${workId}-${seasonNumber}-${episodeNumber}`, seasonNumber, episodeNumber, airDate: day },
  } as unknown as CalendarEntry,
})
const film = (workId: string, day: string) => ({
  day,
  entry: { kind: 'release', workId, date: day, releaseTypes: ['cinema'] } as unknown as CalendarEntry,
})

describe('the week on the front page', () => {
  it('gives a work one frame, on its first day, with that day’s episodes in order', () => {
    const frames = framesOf([
      airing('potter', '2026-12-26', 1, 2),
      airing('simpsons', '2026-12-26', 38, 12),
      airing('potter', '2026-12-26', 1, 1),
      airing('potter', '2027-01-01', 1, 3),
      film('matrix', '2026-12-27'),
      film('matrix', '2026-12-28'),
    ])
    expect(frames.map((f) => [f.workId, f.day, f.later])).toEqual([
      ['potter', '2026-12-26', 1],
      ['simpsons', '2026-12-26', 0],
      ['matrix', '2026-12-27', 0],
    ])
    expect(frames[0]!.episodes.map((e) => e.episodeNumber)).toEqual([1, 2])
    expect(frames[2]!.release?.date).toBe('2026-12-27')
    expect(framesOf([])).toEqual([])
  })

  it('says several episodes in one code', () => {
    const e = (seasonNumber: number, episodeNumber: number) => ({ seasonNumber, episodeNumber })
    expect(spanCode([e(1, 4)])).toBe('S01E04')
    expect(spanCode([e(1, 1), e(1, 2)])).toBe('S01E01–E02')
    expect(spanCode([e(2, 9), e(2, 10), e(2, 11)])).toBe('S02E09–E11')
    expect(spanCode([e(1, 1), e(1, 5)])).toBe('S01E01 + E05')
    expect(spanCode([e(1, 13), e(2, 1)])).toBe('S01E13 + S02E01')
    expect(spanCode([])).toBe('')
  })
})

describe('a row of posters', () => {
  const of = (n: number) => Array.from({ length: n }, (_, index) => ({ id: `w${index}` }))

  it('leaves out what is above it while a row is left', () => {
    const left = notYetShown(of(12), new Set(['w0', 'w3']))
    expect(left).toHaveLength(10)
    expect(left.map((work) => work.id)).not.toContain('w3')
  })

  it('repeats rather than leaving a hole, in a small catalogue', () => {
    expect(notYetShown(of(4), new Set(['w0', 'w1']))).toEqual(of(4))
    expect(notYetShown(of(2), new Set(['w9']))).toEqual(of(2))
  })
})
