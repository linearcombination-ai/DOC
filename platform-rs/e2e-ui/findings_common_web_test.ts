// The findings note on the STET and Passages result pages (task doc-rs-findings-common; platform-rs/docs/L10N.md, "Findings for STET and Passages"). The note is the kit's, the same
// component as DOC's (DOC's own tests are in l10n_web_test.ts, "the findings note on the result page"): under the download link, "N notes about this document" only for a warning or a
// problem (a quiet "Details about this document" when there is only information), opening into three plain groups (what you provided, the Bible text, the source resources), a count
// and a few places for what happened many times, the backend's own English under "Technical detail", and nothing at all when there is no file.
//
// Each app asks its own API for the summary of the findings file (`GET /stet/findings/<key>`, `GET /passages/findings/<key>`). The wizard's data calls, the generation and that summary
// are stubbed, so the test does not depend on the data of the day or on a real job; what the real services write and summarise is proved by the Rust tests (doc-jobs
// `findings_summary`, both svc crates) and, on the stack, by the two route tests at the end.
import { expect, test } from '@playwright/test'
import type { Page } from '@playwright/test'

const UI = process.env.UI_BASE ?? 'http://localhost:8001'
const API = process.env.API_BASE ?? 'http://localhost:5005'
const KEY = 'findings_common_fixture_key'

/** The same rows as no_bible_web_test.ts: one heart language (xyz) so both tabs of the picker have rows. */
const ROWS = [
  ['en', 'English', true],
  ['vi', 'Tiếng Việt (Vietnamese)', true],
  ['pmy', 'Papuan Malay', true],
  ['xyz', 'Xyz heart', false]
]

/** What the API's summary looks like for a STET document: input problems, missing verses with a count and places, a source defect, and an entry the page hides. */
const STET_SUMMARY = [
  { code: 'compat_flags', severity: 'info', message: 'flags: all twelve reading flags on' },
  { code: 'source_header_row', severity: 'warning', message: 'table 1, row 1: looks like a header row (the first cell "Terms")', location: 'table 1, row 1' },
  { code: 'source_row_empty', severity: 'info', count: 2, examples: ['table 1, row 18', 'table 1, row 40'], message: 'table 1, row 18: the row is completely empty' },
  { code: 'verse_missing', severity: 'warning', lang: 'vi', count: 12, examples: ['John 3:99', 'John 3:100', 'Mark 1:99'], message: 'target: John 3:99 is not in the book; the text is empty' },
  { code: 'verse-number-glued', severity: 'warning', origin: 'source', count: 2, book: 'jud', lang: 'vi', samples: [{ chapter: 1, verse: 2 }], message: 'verse-number-glued · JUD 1:2 · verse number 2 is written together with the first word of the verse' }
]

/** The same for a Passages document: summarised by code and language, never by passage. */
const PASSAGES_SUMMARY = [
  { code: 'compat_flags', severity: 'info', message: 'flags' },
  { code: 'no_usfm_resource', severity: 'warning', lang: 'vi', message: 'vi has no scripture resource for the requested books; its passages are empty' },
  { code: 'no_verse_text_notice', severity: 'info', lang: 'vi', cells: 6, message: 'No Bible text is available for vi in the source catalog' },
  { code: 'verse_not_found', severity: 'warning', lang: 'en', count: 7, examples: ['Luke 3:99', 'Luke 4:99'], message: 'verse(s) 99 are not in en\'s text of luk' },
  { code: 'passage_unpaired', severity: 'warning', lang: 'en', count: 1, examples: ['Luke 3:16'], message: 'Luke 3:16 has no counterpart in vi\'s list' }
]

const INFO_ONLY = [
  { code: 'compat_flags', severity: 'info', message: 'flags' },
  { code: 'source_row_empty', severity: 'info', count: 1, examples: ['table 1, row 3'], message: 'table 1, row 3: the row is completely empty' }
]

const note = (page: Page) => page.getByTestId('doc-findings')
const errors = (page: Page) => {
  const seen: string[] = []
  page.on('pageerror', (e) => seen.push(String(e)))
  return seen
}

async function stubCommon(page: Page) {
  await page.route(/:5005\/language_codes_and_names/, (route) => route.fulfill({ json: ROWS }))
  await page.route(/:5005\/book_codes_for_lang_from_usfm_only\//, (route) => route.fulfill({ json: [] }))
  await page.route(/:5005\/(passages|stet)\/languages_without_bible/, (route) => route.fulfill({ json: { lang_codes: [] } }))
}

/** Through the STET wizard to the Generate page, generate (stubbed), wait until the page is complete. `findings` answers the summary. */
async function generateStet(page: Page, findings: Parameters<Page['route']>[1]) {
  await stubCommon(page)
  await page.route(/:5005\/stet\/source_languages/, (route) => route.fulfill({ json: [ROWS[0], ROWS[3]] }))
  await page.route(/:5005\/stet\/target_languages\//, (route) => route.fulfill({ json: ROWS.slice(1) }))
  await page.route(/:5005\/stet\/documents_docx$/, (route) => route.fulfill({ json: { task_id: 'stet-findings-task' } }))
  await page.route(/:5005\/stet\/task_status\/stet-findings-task/, (route) => route.fulfill({ json: { state: 'SUCCESS', result: KEY } }))
  await page.route(`**/stet/findings/${KEY}`, findings)
  await page.goto(`${UI}/stet`)
  await page.getByLabel('English (en)').check()
  await page.getByRole('button', { name: 'Next' }).click()
  await page.getByLabel('Tiếng Việt (Vietnamese) (vi)').check()
  await page.getByRole('button', { name: 'Next' }).click()
  await page.waitForURL('**/stet/settings', { timeout: 90_000 })
  await page.getByRole('button', { name: 'Generate File' }).click()
  await expect(page.getByText('Complete!')).toBeVisible({ timeout: 60_000 }) // the page polls every five seconds
}

async function generatePassages(page: Page, findings: Parameters<Page['route']>[1]) {
  await stubCommon(page)
  await page.route(/:5005\/passages\/document_docx$/, (route) => route.fulfill({ json: { task_id: 'passages-findings-task' } }))
  await page.route(/:5005\/passages\/task_status\/passages-findings-task/, (route) => route.fulfill({ json: { state: 'SUCCESS', result: KEY } }))
  await page.route(`**/passages/findings/${KEY}`, findings)
  await page.goto(`${UI}/passages/language`)
  await expect(page.getByLabel('English (en)')).toBeVisible({ timeout: 90_000 })
  await page.getByLabel('English (en)').check()
  await page.getByLabel('Tiếng Việt (Vietnamese) (vi)').check()
  await page.getByRole('button', { name: 'Next' }).click()
  await page.waitForURL('**/passages/passages', { timeout: 90_000 })
  await page.getByRole('button', { name: 'Next' }).click()
  await page.waitForURL('**/passages/settings', { timeout: 90_000 })
  await page.getByRole('button', { name: 'Generate File' }).click()
  await expect(page.getByText('Complete!')).toBeVisible({ timeout: 60_000 })
}

test.describe('STET: the findings note under the download link', () => {
  test.use({ viewport: { width: 1200, height: 800 } })

  test('shows a count of the notes that matter, in three plain groups, with the count and places of what happened many times', async ({ page }) => {
    test.setTimeout(240_000)
    const seen = errors(page)
    await generateStet(page, (route) => route.fulfill({ json: STET_SUMMARY }))
    // `compat_flags` is in the file and not on the page: four notes, a warning among them
    await expect(note(page)).toBeVisible()
    await expect(note(page).locator('summary').first()).toHaveText('4 notes about this document')
    await expect(note(page)).toHaveAttribute('data-note', 'true')
    // under the download button, not above it
    const buttonBox = await page.getByRole('button', { name: /Download/ }).first().boundingBox()
    const noteBox = await note(page).boundingBox()
    expect(buttonBox).not.toBeNull()
    expect(noteBox!.y).toBeGreaterThan(buttonBox!.y + buttonBox!.height - 1)
    await expect(page.getByText('About what you provided')).toBeHidden()

    await note(page).locator('summary').first().click()
    const input = note(page).locator('section[data-group=input]')
    await expect(input.getByRole('heading', { name: 'About what you provided' })).toBeVisible()
    await expect(input.locator('li')).toHaveCount(2)
    // the warning before the quiet note
    await expect(input.locator('li').nth(0)).toHaveAttribute('data-code', 'source_header_row')
    await expect(input.locator('li').nth(0)).toContainText('A row that looks like a heading was used as an entry')
    await expect(input.locator('li').nth(0).locator('.finding-badge')).toHaveText('Warning')
    await expect(input.locator('li').nth(1)).toHaveAttribute('data-code', 'source_row_empty')
    await expect(input.locator('li').nth(1).locator('.finding-badge')).toHaveText('Note')
    await expect(input.locator('li').nth(1).getByTestId('finding-examples')).toHaveText('table 1, row 18 · table 1, row 40 · In this document: 2')

    const text = note(page).locator('section[data-group=text]')
    await expect(text.getByRole('heading', { name: 'About the Bible text' })).toBeVisible()
    await expect(text.locator('li')).toHaveCount(1)
    await expect(text.locator('li')).toContainText('Some verses were not found')
    await expect(text.getByTestId('finding-examples')).toHaveText('John 3:99 · John 3:100 · Mark 1:99 · In this document: 12')

    // the source group is folded, with the neutral pointer; the glued verse number blames nobody
    const source = note(page).locator('details[data-group=source]')
    await expect(source.locator(':scope > summary')).toHaveText('About the source resources (1)')
    await expect(source.getByText('A verse number is joined to the first word in the source')).toBeHidden()
    await source.locator(':scope > summary').click()
    await expect(source.getByText('A verse number is joined to the first word in the source')).toBeVisible()
    await expect(source.getByText('so the number and the word are read together')).toBeVisible()
    await expect(source.getByTestId('doc-findings-source-origin')).toBeVisible()

    // the backend's own English stays under Technical detail
    const technical = text.locator('li').locator('details')
    await expect(technical.getByText('target: John 3:99 is not in the book')).toBeHidden()
    await technical.locator('summary').click()
    await expect(technical.getByText('target: John 3:99 is not in the book')).toBeVisible()
    // the hidden code is not there at all
    await expect(page.locator('[data-code=compat_flags]')).toHaveCount(0)
    expect(seen).toEqual([])
  })

  test('a document with only information has a quiet link, not a note', async ({ page }) => {
    test.setTimeout(240_000)
    await generateStet(page, (route) => route.fulfill({ json: INFO_ONLY }))
    await expect(note(page)).toBeVisible()
    await expect(note(page)).toHaveAttribute('data-note', 'false')
    await expect(note(page).locator('summary').first()).toHaveText('Details about this document')
    await expect(page.getByText(/notes? about this document/)).toHaveCount(0)
  })

  test('no findings file, a failed request and a broken body show nothing and no error', async ({ page }) => {
    test.setTimeout(240_000)
    const seen = errors(page)
    await generateStet(page, (route) => route.fulfill({ status: 404, json: { detail: 'no findings for this document' } }))
    await expect(page.getByText('Complete!')).toBeVisible()
    await expect(note(page)).toHaveCount(0)
    expect(seen).toEqual([])
  })
})

test.describe('Passages: the findings note under the download link', () => {
  test.use({ viewport: { width: 1200, height: 800 } })

  test('says "no Bible text" once, and a language and a count for the verses that were not found', async ({ page }) => {
    test.setTimeout(240_000)
    const seen = errors(page)
    await generatePassages(page, (route) => route.fulfill({ json: PASSAGES_SUMMARY }))
    // compat_flags and the quiet "no Bible text" notice (the warning says it) are not counted: three notes
    await expect(note(page).locator('summary').first()).toHaveText('3 notes about this document')
    await note(page).locator('summary').first().click()
    const document = note(page).locator('section[data-group=document]')
    await expect(document.locator('li')).toHaveCount(1)
    await expect(document.locator('li')).toHaveAttribute('data-code', 'no_usfm_resource')
    await expect(document.locator('li')).toContainText('No Bible text for this language')
    await expect(document.locator('li .finding-subject')).toHaveText('vi')
    await expect(page.locator('[data-code=no_verse_text_notice]')).toHaveCount(0)
    const text = note(page).locator('section[data-group=text]')
    await expect(text.locator('li')).toHaveCount(1)
    await expect(text.getByTestId('finding-examples')).toHaveText('Luke 3:99 · Luke 4:99 · In this document: 7')
    const input = note(page).locator('section[data-group=input]')
    await expect(input.locator('li')).toHaveCount(1)
    await expect(input.locator('li')).toContainText('A passage is in only one of the two languages')
    expect(seen).toEqual([])
  })

  test('no findings file shows nothing', async ({ page }) => {
    test.setTimeout(240_000)
    await generatePassages(page, (route) => route.fulfill({ status: 404, json: { detail: 'no findings for this document' } }))
    await expect(note(page)).toHaveCount(0)
  })
})

test.describe('the routes on the stack', () => {
  for (const path of ['/stet/findings/no_such_document_key', '/passages/findings/no_such_document_key']) {
    test(`GET ${path} is a 404 for a document with no findings file`, async ({ request }) => {
      const response = await request.get(`${API}${path}`)
      expect(response.status()).toBe(404)
    })
  }
})
