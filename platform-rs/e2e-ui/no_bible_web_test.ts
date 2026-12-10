// The early warning for a language that has no Bible text in the catalog (task doc-rs-passages-no-bible-warning; platform-rs/docs/L10N.md, "The early warning"). One alert component
// (the kit's `NoBibleWarning`) and one fetch serve the STET and Passages pages; each app has its own route and its own words:
//
//   * Passages: a quiet note (role `status`) names the language on the language step and above the Generate button, and **Generate stays enabled**: the document is still made, with
//     empty cells for that language. A language that has a Bible (en, vi) shows no note.
//   * STET (unchanged by the move into the kit): the alert (role `alert`) names the language and Generate is disabled.
//   * the two routes answer on the stack (`/passages/languages_without_bible`, `/stet/languages_without_bible`): `{"lang_codes": [...]}`, whatever the catalog of the day holds.
//
// The page-level tests stub the language lists and the list of languages without a Bible, so they do not depend on the catalog of the day (the stack's own answer is checked once,
// by the route tests at the end; the service's own tests, crates/doc-passages-svc/tests/svc.rs and crates/doc-stet-svc/tests/svc.rs, prove the list from a catalog with pmy).
import { expect, test } from '@playwright/test'
import type { Page } from '@playwright/test'

const UI = process.env.UI_BASE ?? 'http://localhost:8001'
const API = process.env.API_BASE ?? 'http://localhost:5005'

/** English and Vietnamese have a Bible in the catalog; Papuan Malay (pmy) has only tn, tq and tw. One heart language so both tabs of the picker have rows. */
const ROWS = [
  ['en', 'English', true],
  ['vi', 'Tiếng Việt (Vietnamese)', true],
  ['pmy', 'Papuan Malay', true],
  ['xyz', 'Xyz heart', false]
]

async function stubLists(page: Page) {
  await page.route(/:5005\/language_codes_and_names/, (route) => route.fulfill({ json: ROWS }))
  await page.route(/:5005\/book_codes_for_lang_from_usfm_only\//, (route) => route.fulfill({ json: [] }))
  await page.route(/:5005\/(passages|stet)\/languages_without_bible/, (route) => route.fulfill({ json: { lang_codes: ['pmy'] } }))
}

const NOTE = (page: Page) => page.getByTestId('no-bible-warning')
const PMY_SENTENCE = 'Papuan Malay has no Bible text in our catalog. You can still make this document, but the verse cells for Papuan Malay will be empty.'

test.describe('Passages', () => {
  test.use({ viewport: { width: 1200, height: 800 } })

  test('the language step names Papuan Malay when it is chosen and not English or Vietnamese; the note is a status, not an alert', async ({ page }) => {
    await stubLists(page)
    await page.goto(`${UI}/passages/language`)
    await expect(page.getByLabel('English (en)')).toBeVisible({ timeout: 90_000 })
    await page.getByLabel('English (en)').check()
    await page.getByLabel('Tiếng Việt (Vietnamese) (vi)').check()
    // the list has been asked for by now (the page asks once, when it opens); a Bible in both languages: no note
    await expect(NOTE(page)).toHaveCount(0)
    await page.getByLabel('Tiếng Việt (Vietnamese) (vi)').uncheck()
    await page.getByLabel('Papuan Malay (pmy)').check()
    await expect(NOTE(page)).toHaveCount(1)
    await expect(NOTE(page)).toHaveAttribute('data-lang', 'pmy')
    await expect(NOTE(page)).toHaveAttribute('role', 'status')
    await expect(NOTE(page)).toHaveText(PMY_SENTENCE)
    // choosing it again after un-choosing it: the note goes with the choice
    await page.getByLabel('Papuan Malay (pmy)').uncheck()
    await expect(NOTE(page)).toHaveCount(0)
    // the Next button is not touched: the person can go on
    await page.getByLabel('Papuan Malay (pmy)').check()
    await expect(page.getByRole('button', { name: 'Next' })).toBeEnabled()
  })

  test('the Generate page shows the note above Generate, Generate stays enabled, and a click sends the request', async ({ page }) => {
    await stubLists(page)
    let body: Record<string, unknown> = {}
    await page.route(/:5005\/passages\/document_docx$/, (route) => {
      body = route.request().postDataJSON() as Record<string, unknown>
      return route.fulfill({ status: 500, json: { detail: 'stubbed by the test' } })
    })
    await page.goto(`${UI}/passages/language`)
    await expect(page.getByLabel('English (en)')).toBeVisible({ timeout: 90_000 })
    await page.getByLabel('English (en)').check()
    await page.getByLabel('Papuan Malay (pmy)').check()
    await page.getByRole('button', { name: 'Next' }).click()
    await page.waitForURL('**/passages/passages', { timeout: 90_000 })
    await page.getByRole('button', { name: 'Next' }).click()
    await page.waitForURL('**/passages/settings', { timeout: 90_000 })
    await expect(NOTE(page)).toHaveCount(1)
    await expect(NOTE(page)).toHaveText(PMY_SENTENCE)
    const generate = page.getByRole('button', { name: 'Generate File' })
    await expect(generate).toBeEnabled()
    // the note is above the button
    const noteBox = await NOTE(page).boundingBox()
    const buttonBox = await generate.boundingBox()
    expect(noteBox!.y + noteBox!.height).toBeLessThanOrEqual(buttonBox!.y)
    await generate.click()
    await expect.poll(() => Object.keys(body).length).toBeGreaterThan(0)
    expect([body.lang0_code, body.lang1_code]).toEqual(['en', 'pmy'])
  })

  test('with a language that has a Bible on the Generate page there is no note', async ({ page }) => {
    await stubLists(page)
    await page.goto(`${UI}/passages/language`)
    await expect(page.getByLabel('English (en)')).toBeVisible({ timeout: 90_000 })
    await page.getByLabel('English (en)').check()
    await page.getByLabel('Tiếng Việt (Vietnamese) (vi)').check()
    await page.getByRole('button', { name: 'Next' }).click()
    await page.waitForURL('**/passages/passages', { timeout: 90_000 })
    await page.getByRole('button', { name: 'Next' }).click()
    await page.waitForURL('**/passages/settings', { timeout: 90_000 })
    await expect(page.getByRole('button', { name: 'Generate File' })).toBeEnabled()
    await expect(NOTE(page)).toHaveCount(0)
  })
})

test.describe('STET (unchanged)', () => {
  test.use({ viewport: { width: 1200, height: 800 } })

  test('the target page and the Generate page show the red alert for Papuan Malay and Generate is disabled', async ({ page }) => {
    await stubLists(page)
    await page.route(/:5005\/stet\/source_languages/, (route) => route.fulfill({ json: [ROWS[0], ROWS[3]] }))
    await page.route(/:5005\/stet\/target_languages\//, (route) => route.fulfill({ json: ROWS.slice(1) }))
    await page.goto(`${UI}/stet`)
    await page.getByLabel('English (en)').check()
    await page.getByRole('button', { name: 'Next' }).click()
    await page.getByLabel('Papuan Malay (pmy)').check()
    await expect(NOTE(page)).toHaveCount(1)
    await expect(NOTE(page)).toHaveAttribute('role', 'alert')
    await expect(NOTE(page)).toContainText('Papuan Malay has no Bible text in our catalog, so a STET document cannot be made with it.')
    await page.getByRole('button', { name: 'Next' }).click()
    await page.waitForURL('**/stet/settings', { timeout: 90_000 })
    await expect(NOTE(page)).toHaveCount(1)
    await expect(page.getByRole('button', { name: 'Generate File' })).toBeDisabled()
  })
})

test.describe('the routes on the stack', () => {
  for (const path of ['/passages/languages_without_bible', '/stet/languages_without_bible']) {
    test(`GET ${path} answers {"lang_codes": [...]} of strings`, async ({ request }) => {
      const response = await request.get(`${API}${path}`)
      expect(response.status()).toBe(200)
      const body = (await response.json()) as { lang_codes: unknown }
      expect(Array.isArray(body.lang_codes)).toBe(true)
      expect((body.lang_codes as unknown[]).every((c) => typeof c === 'string')).toBe(true)
    })
  }
})
