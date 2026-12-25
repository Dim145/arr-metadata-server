import { describe, expect, it } from 'vitest'

import { work } from './fixtures'
import { isStreamingPlatform, releaseDay, releasedNotAired } from './platforms'
import { certificationIn, cinemaDayIn, countryCode, readerRegion, releasesIn } from './releases'

describe('a reader’s country', () => {
  it('is a two-letter code, upper case, or nothing', () => {
    expect(countryCode(' fr ')).toBe('FR')
    expect(countryCode('FRA')).toBeUndefined()
    expect(countryCode(null)).toBeUndefined()
  })

  const me = { identity: 'x', canWrite: false, isAdmin: false, publicBrowse: true, region: 'be', regionChosen: true }

  it('is the one they picked, then the one set for them', () => {
    expect(readerRegion(me, 'fr', 'CA', ['fr-FR'])).toBe('CA')
    expect(readerRegion(me, 'fr', undefined, ['fr-FR'])).toBe('BE')
    expect(readerRegion(me, 'en', undefined, ['en-GB'])).toBe('BE')
  })

  it('is their language’s where the server’s is only a guess', () => {
    const guessed = { ...me, region: 'US', regionChosen: false }
    expect(readerRegion(guessed, 'fr', undefined, ['fr-FR', 'en-US'])).toBe('FR')
    // The one the browser names beside the language, before the language's own.
    expect(readerRegion(guessed, 'fr', undefined, ['en-US', 'fr-CA'])).toBe('CA')
    expect(readerRegion(guessed, 'fr', undefined, ['en-US', 'fr'])).toBe('FR')
    expect(readerRegion(undefined, 'fr', undefined, ['fr'])).toBe('FR')
  })

  it('stays the server’s for whoever reads in English, which is no one country’s', () => {
    const guessed = { ...me, region: 'FR', regionChosen: false }
    expect(readerRegion(guessed, 'en', undefined, ['en-US', 'en'])).toBe('FR')
    expect(readerRegion(undefined, 'en', undefined, ['en-GB'])).toBe('US')
  })
})

describe('a film’s releases in a country', () => {
  const film = work({
    kind: 'movie',
    contentRating: 'PG-13',
    contentRatingCountry: 'US',
    releases: [
      { country: 'FR', releaseType: 'digital', date: '2010-12-01', certification: 'TP' },
      { country: 'fr', releaseType: 'theatrical', date: '2010-07-21', certification: 'Tous publics' },
      { country: 'FR', certification: '12' },
      { country: 'FR', releaseType: 'premiere', date: '2010-07-08' },
      { country: 'US', releaseType: 'theatrical', date: '2010-07-16', certification: 'PG-13' },
    ],
  })

  it('come earliest first, a rating with no day after the dated ones', () => {
    expect(releasesIn(film, 'FR').map((r) => r.date ?? r.certification)).toEqual(['2010-07-08', '2010-07-21', '2010-12-01', '12'])
  })

  it('give the rating of the cinemas before the rest', () => {
    expect(certificationIn(film, 'FR')).toBe('Tous publics')
  })

  it('give the record’s own rating where it is that country’s', () => {
    expect(certificationIn(film, 'US')).toBe('PG-13')
  })

  it('open in cinemas on the first theatrical day, not at a festival', () => {
    expect(cinemaDayIn(film, 'FR')).toBe('2010-07-21')
    expect(cinemaDayIn(film, 'DE')).toBeUndefined()
  })
})

describe('a streaming platform', () => {
  it('is known by its whole name, not a fragment of a longer one', () => {
    expect(isStreamingPlatform('Amazon Prime Video')).toBe(true)
    expect(isStreamingPlatform('HBO Max')).toBe(true)
    expect(isStreamingPlatform('Maxx')).toBe(false)
    expect(isStreamingPlatform('AMC')).toBe(false)
    expect(isStreamingPlatform(undefined)).toBe(false)
  })

  it('puts a season up on a day: its midnight UTC is a release, not a broadcast', () => {
    const midnight = { day: '2016-07-15', moment: new Date('2016-07-16T00:00:00Z') }
    expect(releasedNotAired('Netflix', midnight)).toBe(true)
    expect(releasedNotAired('AMC', midnight)).toBe(false)
    expect(releasedNotAired('Netflix', { day: '2016-07-15', moment: new Date('2016-07-16T01:00:00Z') })).toBe(false)
    // The day that midnight opens, for a reader in Los Angeles too.
    expect(releaseDay(midnight)).toBe('2016-07-16')
  })
})
