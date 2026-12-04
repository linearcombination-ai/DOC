// The words of the web pages in another language (stage 4 of the localization plan, platform-rs/docs/L10N.md), through the real stack: the Passages and the STET
// pages, the picker, the catalog route and the approval switch.
//
// One file for both settings of the switch. The stack says which one it runs (GET /l10n/web/languages), the job says which one it expects (EXPECT_APPROVAL=required|draft),
// and a stack that runs the other one fails the first test instead of skipping everything:
//   required  English everywhere, no picker, a stored or browser language changes nothing, and the API serves no draft text;
//   draft     the six test languages are offered; choosing one changes the text of a Passages page and of a STET page without a reload, sets <html lang dir>, is kept for the
//             next visit, falls back to English per string, and the browser's language is the default.
// It is not one of DOC's own test files (frontend/tests/e2e): they run against DOC's own stack too, which has no such route. CI mounts this directory into the tests image.
import { expect, test } from '@playwright/test'
import type { Page } from '@playwright/test'

const UI = 'http://localhost:8001'
const API = 'http://localhost:5005'
const EXPECTED = process.env.EXPECT_APPROVAL ?? 'draft'

const STET_SOURCE = `${UI}/stet/source_languages`
const PASSAGES_LANGUAGE = `${UI}/passages/language`


async function approval(page: Page): Promise<string> {
  const response = await page.request.get(`${API}/l10n/web/languages`)
  expect(response.ok()).toBe(true)
  return ((await response.json()) as { approval: string }).approval
}

test.use({ viewport: { width: 1200, height: 800 }, locale: 'en-US' })

test('the stack runs the approval switch this job expects', async ({ page }) => {
  expect(await approval(page)).toBe(EXPECTED)
})

test.describe('required: English, as before', () => {
  test.skip(EXPECTED !== 'required', 'the switch is `draft` in this run')

  test('the API serves no draft text and offers English alone', async ({ page }) => {
    const list = (await (await page.request.get(`${API}/l10n/web/languages`)).json()) as { languages: { code: string }[] }
    expect(list.languages.map((l) => l.code)).toEqual(['en'])
    for (const lang of ['nl', 'ne', 'es-419', 'fr', 'hi', 'id']) {
      const c = (await (await page.request.get(`${API}/l10n/web/catalog/${lang}`)).json()) as { language: string; messages: Record<string, string> }
      expect(c.language, lang).toBe('en')
      expect(Object.keys(c.messages), lang).toHaveLength(0)
    }
  })

  test('STET and Passages are English, with no picker, whatever was stored or the browser asks for', async ({ page, context }) => {
    await context.addInitScript(() => localStorage.setItem('doc.interface_language', 'fr'))
    await page.goto(STET_SOURCE)
    await expect(page.getByRole('heading', { name: 'Select the source language' })).toBeVisible()
    await expect(page.getByLabel('Interface language')).toHaveCount(0)
    await expect(page.locator('html')).toHaveAttribute('lang', 'en')
    await page.goto(PASSAGES_LANGUAGE)
    await expect(page.getByRole('heading', { name: 'Select up to 2 languages' })).toBeVisible()
    await expect(page.getByLabel('Interface language')).toHaveCount(0)
  })

  test.describe('a Dutch browser', () => {
    test.use({ locale: 'nl-NL' })
    test('still gets English', async ({ page }) => {
      await page.goto(STET_SOURCE)
      await expect(page.getByRole('heading', { name: 'Select the source language' })).toBeVisible()
      await page.waitForTimeout(1500) // the language list has been asked for and answered by now
      await expect(page.getByRole('heading', { name: 'Select the source language' })).toBeVisible()
    })
  })
})

test.describe('draft: the test languages', () => {
  test.skip(EXPECTED !== 'draft', 'the switch is `required` in this run')

  test('the API offers the six languages with their own names', async ({ page }) => {
    const list = (await (await page.request.get(`${API}/l10n/web/languages`)).json()) as { languages: { code: string; name: string }[] }
    expect(list.languages.map((l) => `${l.code}=${l.name}`)).toEqual([
      'en=English',
      'es-419=Español (Latinoamérica)',
      'fr=Français',
      'hi=हिन्दी',
      'id=Bahasa Indonesia',
      'ne=नेपाली',
      'nl=Nederlands'
    ])
  })

  test('the picker changes a STET page without a reload, sets lang and dir, and is remembered', async ({ page }) => {
    await page.goto(STET_SOURCE)
    const picker = page.getByLabel('Interface language')
    await expect(picker).toBeVisible()
    await expect(picker.locator('option')).toHaveText(['English', 'Español (Latinoamérica)', 'Français', 'हिन्दी', 'Bahasa Indonesia', 'नेपाली', 'Nederlands'])
    await expect(page.getByRole('heading', { name: 'Select the source language' })).toBeVisible()
    await page.evaluate(() => ((window as unknown as { marker: string }).marker = 'same page'))

    await picker.selectOption('fr')
    await expect(page.getByRole('heading', { name: 'Sélectionnez la langue source' })).toBeVisible()
    await expect(page.locator('html')).toHaveAttribute('lang', 'fr')
    await expect(page.locator('html')).toHaveAttribute('dir', 'ltr')
    await expect(page.getByRole('heading', { name: 'Langue source', level: 2 })).toBeVisible() // the basket
    await expect(page.getByLabel("Langue de l'interface")).toBeVisible()
    expect(await page.evaluate(() => (window as unknown as { marker: string }).marker)).toBe('same page') // no reload

    await page.reload() // remembered for the next visit
    await expect(page.getByRole('heading', { name: 'Sélectionnez la langue source' })).toBeVisible()
    await expect(page.locator('html')).toHaveAttribute('lang', 'fr')

    await page.getByLabel("Langue de l'interface").selectOption('en')
    await expect(page.getByRole('heading', { name: 'Select the source language' })).toBeVisible()
    await expect(page.locator('html')).toHaveAttribute('lang', 'en')
  })

  for (const [code, heading, passages] of [
    ['nl', 'Kies de brontaal', 'Kies maximaal 2 talen'],
    ['ne', 'स्रोत भाषा छान्नुहोस्', 'बढीमा 2 भाषा छान्नुहोस्'],
    ['es-419', 'Selecciona el idioma de origen', 'Elige hasta 2 idiomas'],
    ['hi', 'स्रोत भाषा चुनें', 'अधिकतम 2 भाषाएँ चुनें'],
    ['id', 'Pilih bahasa sumber', 'Pilih hingga 2 bahasa'],
    ['fr', 'Sélectionnez la langue source', "Choisissez jusqu'à 2 langues"]
  ] as const) {
    test(`${code}: a STET page and a Passages page are in the language`, async ({ page }) => {
      await page.goto(STET_SOURCE)
      await page.getByLabel('Interface language').selectOption(code)
      await expect(page.getByRole('heading', { name: heading })).toBeVisible()
      await expect(page.locator('html')).toHaveAttribute('lang', code)
      // the choice is shared by the apps (one origin, one stored choice): the Passages page opens in the language
      await page.goto(PASSAGES_LANGUAGE)
      await expect(page.getByRole('heading', { name: passages })).toBeVisible()
      await expect(page.locator('html')).toHaveAttribute('lang', code)
    })
  }

  test('the Passages wizard: the steps, the basket and the plural of the language', async ({ page }) => {
    await page.goto(PASSAGES_LANGUAGE)
    await page.getByLabel('Interface language').selectOption('fr')
    await expect(page.getByRole('heading', { name: "Choisissez jusqu'à 2 langues" })).toBeVisible()
    await expect(page.getByText('Vos sélections apparaîtront ici dès qu\'une langue sera choisie')).toBeVisible()
    await expect(page.getByRole('button', { name: 'Suivant' })).toBeVisible()
    await expect(page.getByRole('button', { name: 'Retour' })).toBeVisible()
    await expect(page.getByText('Vos sélections').first()).toBeVisible()
  })

  test('a string the language lacks is English, the rest is the language', async ({ page }) => {
    await page.route('**/l10n/web/catalog/fr', async (route) => {
      const response = await route.fetch()
      const body = (await response.json()) as { messages: Record<string, string> }
      delete body.messages['stet_select_source_language']
      await route.fulfill({ response, json: body })
    })
    await page.goto(STET_SOURCE)
    await page.getByLabel('Interface language').selectOption('fr')
    await expect(page.getByLabel("Langue de l'interface")).toBeVisible() // the catalog has arrived
    await expect(page.getByRole('heading', { name: 'Select the source language' })).toBeVisible()
    await expect(page.getByRole('heading', { name: 'Langue source', level: 2 })).toBeVisible()
  })

  test('the picker offers nothing the server cannot read: a catalog that is empty leaves English', async ({ page }) => {
    await page.route('**/l10n/web/catalog/nl', (route) => route.fulfill({ json: { requested: 'nl', language: 'en', approval: 'draft', version: '0', messages: {} } }))
    await page.goto(STET_SOURCE)
    await page.getByLabel('Interface language').selectOption('nl')
    await page.waitForTimeout(500)
    await expect(page.getByRole('heading', { name: 'Select the source language' })).toBeVisible()
  })

  test.describe('a Dutch browser, nothing stored', () => {
    test.use({ locale: 'nl-NL' })
    test('opens in Dutch', async ({ page }) => {
      await page.goto(STET_SOURCE)
      await expect(page.getByRole('heading', { name: 'Kies de brontaal' })).toBeVisible()
      await expect(page.locator('html')).toHaveAttribute('lang', 'nl')
    })
  })

  test.describe('a German browser, nothing stored', () => {
    test.use({ locale: 'de-DE' })
    test('stays English', async ({ page }) => {
      await page.goto(STET_SOURCE)
      await expect(page.getByRole('heading', { name: 'Select the source language' })).toBeVisible()
      await page.waitForTimeout(1000)
      await expect(page.getByRole('heading', { name: 'Select the source language' })).toBeVisible()
    })
  })
})
