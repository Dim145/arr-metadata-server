import { expect, test } from '@playwright/test'
import { scrollsSideways } from './support/layout'

/**
 * The front page and a work's page, as they are put in order: a work shown
 * once, the ways in that lead somewhere, the sections in the order they are
 * looked for — and what a visitor is not made to download.
 */

test.describe('the front page', () => {
  test('gives each work of the week one frame, however much of it airs', async ({ page }) => {
    await page.goto('/')
    // Drawn once the week is known; a week with nothing in it has no row.
    await expect(page.getByRole('region', { name: /^(where to start|par où entrer)$/i })).toBeVisible()
    const strip = page.getByRole('region', { name: /^(airing this week|à l’antenne cette semaine)$/i })
    test.skip((await strip.count()) === 0, 'nothing airs this week in this catalogue')

    const works = await strip.locator('a[href^="/work/"]').evaluateAll((frames) =>
      frames.map((frame) => frame.getAttribute('href')!.split('/')[2]),
    )
    expect(works.length).toBeGreaterThan(0)
    expect(new Set(works).size).toBe(works.length)
  })

  test('has a door for each of its first genres, onto that genre', async ({ page }) => {
    await page.goto('/')
    const doors = page.getByRole('region', { name: /^(where to start|par où entrer)$/i })
    const links = doors.locator('a[href^="/genre/"]')
    await expect(links).toHaveCount(4)

    // A picture each, never the same one twice.
    const pictures = await links.locator('img').evaluateAll((images) => images.map((image) => image.getAttribute('src')))
    expect(new Set(pictures).size).toBe(4)
    expect(await scrollsSideways(page)).toBe(false)

    const to = await links.first().getAttribute('href')
    await links.first().click()
    await expect(page).toHaveURL(new RegExp(`${to}$`))
    await expect(page.getByRole('heading', { level: 1 })).toBeVisible()
  })

  test('downloads none of the administration’s words', async ({ page }) => {
    const asked: string[] = []
    page.on('request', (request) => asked.push(request.url()))

    for (const path of ['/', '/browse', '/people', '/nowhere-at-all']) {
      await page.goto(path)
      await expect(page.getByRole('heading', { level: 1 })).toBeVisible()
    }
    expect(asked.some((url) => /\/assets\/en-/.test(url))).toBe(true)
    expect(asked.filter((url) => /\/assets\/\w+\.admin-/.test(url))).toEqual([])
  })
})

test.describe('a work’s page', () => {
  test('puts the seasons before the cast, and lists its people once', async ({ page, request }) => {
    const { items } = await (await request.get('/api/v1/items?kind=series&sort=popularity&limit=1')).json()
    await page.goto(`/work/${items[0].id}`)
    await expect(page.locator('#cast')).toBeVisible()

    const order = await page.locator('article section[id]').evaluateAll((sections) =>
      sections
        .filter((section) => ['overview', 'seasons', 'cast', 'gallery', 'titles'].includes(section.id))
        .sort((a, b) => a.getBoundingClientRect().top - b.getBoundingClientRect().top)
        .map((section) => section.id),
    )
    expect(order.slice(0, 3)).toEqual(['overview', 'seasons', 'cast'])
    await expect(page.getByRole('heading', { name: /^(characters|personnages|crew|équipe)$/i })).toHaveCount(0)
  })

  test('keeps what is wanted now and then in the phone’s bar', async ({ page, request, isMobile }) => {
    const { items } = await (await request.get('/api/v1/items?kind=series&sort=popularity&limit=1')).json()
    await page.setViewportSize({ width: 390, height: 844 })
    await page.goto(`/work/${items[0].id}`)

    // The work's own bar, in the site's place: once the work is there.
    await expect(page.getByRole('heading', { level: 1 })).toBeVisible()
    // One way to compare is on the screen: the bar's, once opened.
    const compare = page.getByRole('link', { name: /^(compare|comparer)/i })
    await expect(compare).toBeHidden()
    const more = page.getByRole('button', { name: /^(more|plus)$/i }).last()
    if (isMobile) await more.tap()
    else await more.click()
    await expect(compare.last()).toBeVisible()
    expect(await scrollsSideways(page)).toBe(false)

    await compare.last().click()
    await expect(page).toHaveURL(/\/compare\?a=/)
  })
})
