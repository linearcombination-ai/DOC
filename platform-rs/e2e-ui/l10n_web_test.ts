// The words of the web pages in another language (stage 4 of the localization plan, platform-rs/docs/L10N.md), through the real stack: the Passages and the STET
// pages, DOC's own pages (language selection, books, resources, review: slice 4b), the picker, the catalog route and the approval switch.
//
// One file for both settings of the switch. The stack says which one it runs (GET /l10n/web/languages), the job says which one it expects (EXPECT_APPROVAL=required|draft),
// and a stack that runs the other one fails the first test instead of skipping everything:
//   required  English everywhere, no picker, a stored or browser language changes nothing, and the API serves no draft text;
//   draft     every drafted language is offered (the first round's six and the gateway-language batches); choosing one changes the text of a Passages page and of a STET page without a reload, sets <html lang dir>, is kept for the
//             next visit, falls back to English per string, and the browser's language is the default.
// It is not one of DOC's own test files (frontend/tests/e2e): they run against DOC's own stack too, which has no such route. CI mounts this directory into the tests image.
import { expect, test } from '@playwright/test'
import type { Page } from '@playwright/test'
import { INFO_ONLY, SOURCE_FINDINGS } from './source_findings_fixture'

const UI = process.env.UI_BASE ?? 'http://localhost:8001'
const API = process.env.API_BASE ?? 'http://localhost:5005'
const EXPECTED = process.env.EXPECT_APPROVAL ?? 'draft'

const NAMES: Record<string, string> = { nl: 'Nederlands', ne: 'नेपाली', 'es-419': 'Español', hi: 'हिन्दी', id: 'Bahasa', fr: 'Français' }

const STET_SOURCE = `${UI}/stet/source_languages`
const PASSAGES_LANGUAGE = `${UI}/passages/language`
const DOC_LANGUAGES = `${UI}/languages` // DOC's own first page (frontend/, the image shared with DOC's own stack)


/** The languages the first round drafted (nl ne es-419 fr hi id): the ones whose texts this file knows. Any other drafted language is checked generically from what the API serves. */
const FIRST_ROUND = Object.keys(NAMES)

/** The languages the server has drafts for, when the job knows them (the CI job lists the draft directory); else the first round. Only `required` needs it: nothing is offered then. */
const DRAFTED = (process.env.DRAFT_LANGUAGES ?? '').split(',').filter((l) => l !== '')

/** What the API offers, in its order (English first, then by the languages' own names): the picker lists exactly this. */
async function offered(page: Page): Promise<{ code: string; name: string }[]> {
  const response = await page.request.get(`${API}/l10n/web/languages`)
  expect(response.ok()).toBe(true)
  return ((await response.json()) as { languages: { code: string; name: string }[] }).languages
}

async function approval(page: Page): Promise<string> {
  const response = await page.request.get(`${API}/l10n/web/languages`)
  expect(response.ok()).toBe(true)
  return ((await response.json()) as { approval: string }).approval
}

/** The language picker is a combobox: the input holds the name of the language the page is in; typing narrows the list, a click or Enter chooses. */
const picker = (page: Page, label = 'Interface language') => page.getByRole('combobox', { name: label })

/** Choose a language the way a reader does: open, type what identifies it, pick the one option. */
async function pick(page: Page, query: string, name: string | RegExp, label?: string) {
  const box = picker(page, label)
  await box.click()
  await box.fill(query)
  await page.getByRole('option', { name }).click()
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
    for (const lang of [...new Set([...FIRST_ROUND, ...DRAFTED])]) {
      const c = (await (await page.request.get(`${API}/l10n/web/catalog/${lang}`)).json()) as { language: string; messages: Record<string, string> }
      expect(c.language, lang).toBe('en')
      expect(Object.keys(c.messages), lang).toHaveLength(0)
    }
  })

  test('STET and Passages are English, with no picker, whatever was stored or the browser asks for', async ({ page, context }) => {
    await context.addInitScript(() => localStorage.setItem('doc.interface_language', 'fr'))
    await page.goto(STET_SOURCE)
    await expect(page.getByRole('heading', { name: 'Select the source language' })).toBeVisible()
    await expect(picker(page)).toHaveCount(0)
    await expect(page.locator('.language-picker')).toHaveCount(0) // nothing at all, not an empty box
    await expect(page.locator('html')).toHaveAttribute('lang', 'en')
    await page.goto(PASSAGES_LANGUAGE)
    await expect(page.getByRole('heading', { name: 'Select up to 2 languages' })).toBeVisible()
    await expect(picker(page)).toHaveCount(0)
    await expect(page.locator('.language-picker')).toHaveCount(0) // nothing at all, not an empty box
  })

  test("DOC's own pages are English, with no picker, whatever was stored", async ({ page, context }) => {
    await context.addInitScript(() => localStorage.setItem('doc.interface_language', 'fr'))
    await page.goto(DOC_LANGUAGES)
    await expect(page.getByRole('heading', { name: 'Select up to 2 languages' })).toBeVisible()
    await expect(picker(page)).toHaveCount(0)
    await expect(page.locator('.language-picker')).toHaveCount(0) // nothing at all, not an empty box
    await expect(page.locator('html')).toHaveAttribute('lang', 'en')
    await expect(page.getByLabel('Search Gateway Languages')).toBeVisible()
    await page.getByText('Tiếng Việt (Vietnamese)').click()
    await page.getByRole('button', { name: 'Next' }).click()
    await expect(page.getByRole('heading', { name: 'Select books' })).toBeVisible()
    await expect(page.getByRole('heading', { name: 'Your Selections' })).toBeVisible()
    await expect(picker(page)).toHaveCount(0)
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

  test('the API offers every drafted language with its own name, English first', async ({ page }) => {
    const list = await offered(page)
    expect(list[0]).toMatchObject({ code: 'en', name: 'English', english_name: 'English' })
    const names = new Map(list.map((l) => [l.code, l.name]))
    // the first round's names, as they have always been
    expect(names.get('es-419')).toBe('Español (Latinoamérica)')
    expect(names.get('fr')).toBe('Français')
    expect(names.get('hi')).toBe('हिन्दी')
    expect(names.get('id')).toBe('Bahasa Indonesia')
    expect(names.get('ne')).toBe('नेपाली')
    expect(names.get('nl')).toBe('Nederlands')
    expect(list.every((l) => l.name !== '')).toBe(true)
    expect(new Set(list.map((l) => l.code)).size).toBe(list.length)
  })

  test('every offered language is served in full, in its own language, and is chosen from the picker', async ({ page }) => {
    const list = await offered(page)
    const english = (await (await page.request.get(`${API}/l10n/web/catalog/en`)).json()) as { messages: Record<string, string> }
    expect(Object.keys(english.messages)).toHaveLength(0) // English is the page's own
    const fr = (await (await page.request.get(`${API}/l10n/web/catalog/fr`)).json()) as { messages: Record<string, string> }
    const ids = Object.keys(fr.messages) // the French draft is complete: its ids are the web ids
    expect(ids.length).toBeGreaterThan(100)
    for (const { code } of list.filter((l) => l.code !== 'en')) {
      const c = (await (await page.request.get(`${API}/l10n/web/catalog/${code}`)).json()) as { language: string; approval: string; messages: Record<string, string> }
      expect(c.language, code).toBe(code)
      expect(c.approval, code).toBe('draft')
      expect(Object.keys(c.messages).sort(), `${code}: every web message`).toEqual([...ids].sort())
      expect(c.messages['common_language_name'], code).not.toBe('')
    }
    // one real page load per script family that is on offer (the rest is the HTTP check above): the picker finds it by its own name, the page changes, <html lang> follows
    const samples = ['fr', 'ru', 'th', 'am', 'bn', 'ta', 'km', 'pt-br', 'sw'].filter((c) => list.some((l) => l.code === c))
    for (const code of samples) {
      await page.goto(STET_SOURCE)
      // the choice is remembered: forget the previous sample so the picker is labelled in English again
      await page.evaluate(() => localStorage.removeItem('doc.interface_language'))
      await page.reload()
      const name = list.find((l) => l.code === code)!.name
      const served = (await (await page.request.get(`${API}/l10n/web/catalog/${code}`)).json()) as { messages: Record<string, string> }
      await pick(page, name, name)
      await expect(page.locator('html')).toHaveAttribute('lang', code)
      await expect(page.getByRole('heading', { name: served.messages['stet_select_source_language'] })).toBeVisible()
    }
  })

  test('the picker changes a STET page without a reload, sets lang and dir, and is remembered', async ({ page }) => {
    await page.goto(STET_SOURCE)
    const box = picker(page)
    await expect(box).toBeVisible()
    await expect(box).toHaveValue('English')
    await box.click() // opening shows every language, each by its own name
    const names = (await offered(page)).map((l) => l.name)
    await expect(page.getByRole('option')).toHaveText(names) // the list is the API's: English, then the languages by their own names
    await page.keyboard.press('Escape')
    await expect(page.getByRole('listbox')).toHaveCount(0)
    await expect(page.getByRole('heading', { name: 'Select the source language' })).toBeVisible()
    await page.evaluate(() => ((window as unknown as { marker: string }).marker = 'same page'))

    await box.click()
    await box.fill('fra') // narrows to Français
    await expect(page.getByRole('option')).toHaveText(['Français'])
    await page.getByRole('option', { name: 'Français' }).click()
    await expect(page.getByRole('heading', { name: 'Sélectionnez la langue source' })).toBeVisible()
    await expect(page.locator('html')).toHaveAttribute('lang', 'fr')
    await expect(page.locator('html')).toHaveAttribute('dir', 'ltr')
    await expect(page.getByRole('heading', { name: 'Langue source', level: 2 })).toBeVisible() // the basket
    await expect(picker(page, "Langue de l'interface")).toHaveValue('Français')
    expect(await page.evaluate(() => (window as unknown as { marker: string }).marker)).toBe('same page') // no reload

    await page.reload() // remembered for the next visit
    await expect(page.getByRole('heading', { name: 'Sélectionnez la langue source' })).toBeVisible()
    await expect(page.locator('html')).toHaveAttribute('lang', 'fr')
    await expect(picker(page, "Langue de l'interface")).toHaveValue('Français')

    await pick(page, 'engl', 'English', "Langue de l'interface")
    await expect(page.getByRole('heading', { name: 'Select the source language' })).toBeVisible()
    await expect(page.locator('html')).toHaveAttribute('lang', 'en')
  })

  test('typing narrows the list: the own name without accents, the English name, a code; nothing matching shows no list', async ({ page }) => {
    await page.goto(STET_SOURCE)
    const box = picker(page)
    await box.click()
    await box.fill('FRANCAIS')
    await expect(page.getByRole('option')).toHaveText(['Français'])
    await box.fill('dutch') // the English name
    await expect(page.getByRole('option')).toHaveText(['Nederlands'])
    await box.fill('es-419') // a code
    await expect(page.getByRole('option')).toHaveText(['Español (Latinoamérica)'])
    await box.fill('id')
    await expect(page.getByRole('option').first()).toHaveText('Bahasa Indonesia')
    await box.fill('zzzz')
    await expect(page.getByRole('option')).toHaveCount(0)
    await expect(box).toHaveAttribute('aria-expanded', 'false')
    await box.fill('hi')
    await page.getByRole('option', { name: 'हिन्दी' }).click()
    await expect(page.getByRole('heading', { name: 'स्रोत भाषा चुनें' })).toBeVisible()
  })

  test('a language is found by its English name where the browser has none or another one (Tagalog, Brazilian Portuguese, Plateau Malagasy)', async ({ page }) => {
    const list = await offered(page)
    for (const [code, query] of [['tl', 'tagalog'], ['pt-br', 'brazilian'], ['plt', 'plateau']] as const) {
      const entry = list.find((l) => l.code === code)
      expect(entry, `${code} is offered`).toBeDefined()
      await page.goto(STET_SOURCE)
      const box = picker(page)
      await box.click()
      await box.fill(query)
      await expect(page.getByRole('option')).toHaveText([entry!.name])
    }
  })

  test('the languages of the Brahmic scripts are found by their own name typed in the script and by their English name, and Assamese and Bengali do not find each other', async ({ page }) => {
    const list = await offered(page)
    const english: [string, string][] = [['as', 'assamese'], ['bn', 'bengali'], ['gu', 'gujarati'], ['kn', 'kannada'], ['ml', 'malayalam'], ['mr', 'marathi'], ['or', 'odia'], ['pa', 'punjabi'], ['ta', 'tamil'], ['te', 'telugu']]
    for (const [code, query] of english) {
      const entry = list.find((l) => l.code === code)
      expect(entry, `${code} is offered`).toBeDefined()
      await page.goto(STET_SOURCE)
      const box = picker(page)
      await box.click()
      await box.fill(query) // the English name
      await expect(page.getByRole('option'), `${code}: ${query}`).toHaveText([entry!.name])
      await box.fill(entry!.name) // its own name, as a reader types it
      await expect(page.getByRole('option'), `${code}: ${entry!.name}`).toHaveText([entry!.name])
    }
  })

  test('Amharic, Khmer, Lao, Burmese, Russian, Thai and Urdu in Devanagari are found by their English name and by their own name typed in the script (Ethiopic, Khmer, Lao, Myanmar, Cyrillic, Thai, Devanagari), one option each; Russian by its Cyrillic name too', async ({ page }) => {
    const list = await offered(page)
    const english: [string, string][] = [['am', 'amharic'], ['km', 'khmer'], ['lo', 'lao'], ['my', 'burmese'], ['ru', 'russian'], ['th', 'thai'], ['ur-deva', 'devanagari']]
    for (const [code, query] of english) {
      const entry = list.find((l) => l.code === code)
      expect(entry, `${code} is offered`).toBeDefined()
      await page.goto(STET_SOURCE)
      const box = picker(page)
      await box.click()
      await box.fill(query) // the English name
      await expect(page.getByRole('option'), `${code}: ${query}`).toHaveText([entry!.name])
      await box.fill(entry!.name) // its own name, as a reader types it
      await expect(page.getByRole('option'), `${code}: ${entry!.name}`).toHaveText([entry!.name])
    }
    await page.goto(STET_SOURCE)
    const box = picker(page)
    await box.click()
    await box.fill('РУССКИЙ') // capitals fold too
    await expect(page.getByRole('option')).toHaveText([list.find((l) => l.code === 'ru')!.name])
  })

  test('Standard Arabic, Persian and Urdu (Arabic script, right to left) are found by their own name typed with or without marks and with either yeh or kaf, by their English name and by their code; "urdu" finds Urdu and Urdu in Devanagari, the own name only its own', async ({ page }) => {
    const list = await offered(page)
    const nameOf = (code: string): string => {
      const entry = list.find((l) => l.code === code)
      expect(entry, `${code} is offered`).toBeDefined()
      return entry!.name
    }
    const only: [string, string[]][] = [
      ['arb', ['العربية', 'العربيه', 'عربي', 'الْعَرَبِيَّة', 'arabic', 'ARABIC', 'standard', 'Arabic (Standard)', 'arb']],
      ['fa', ['فارسی', 'فارسي', 'فارس', 'persian', 'farsi', 'Persian (Farsi)']],
      ['ur', ['اردو', 'اُردُو', 'اُردو']],
      ['ur-deva', ['devanagari', 'उर्दू']]
    ]
    for (const [code, queries] of only) {
      for (const query of queries) {
        await page.goto(STET_SOURCE)
        const box = picker(page)
        await box.click()
        await box.fill(query)
        await expect(page.getByRole('option'), `${code}: ${query}`).toHaveText([nameOf(code)])
      }
    }
    // the code: the language whose code starts with it comes first (others may contain the letters in a name)
    for (const code of ['fa', 'ur']) {
      await page.goto(STET_SOURCE)
      const box = picker(page)
      await box.click()
      await box.fill(code)
      await expect(page.getByRole('option').first(), `code ${code}`).toHaveText(nameOf(code))
    }
    // "urdu" is the one query where two languages answer: Urdu in the Arabic script and Urdu in Devanagari
    await page.goto(STET_SOURCE)
    const box = picker(page)
    await box.click()
    await box.fill('urdu')
    await expect(page.getByRole('option')).toHaveCount(2)
    expect([...(await page.getByRole('option').allTextContents())].map((t) => t.trim()).sort()).toEqual([nameOf('ur'), nameOf('ur-deva')].sort())
  })

  test('Chinese (Simplified) is found by its English name, by its own name typed in Han characters (the whole name, a part of it, one character) and by its code, one option each; choosing it shows the page in Chinese with lang zh', async ({ page }) => {
    const list = await offered(page)
    const entry = list.find((l) => l.code === 'zh')
    expect(entry, 'zh is offered').toBeDefined()
    expect(entry!.name).toBe('简体中文')
    for (const query of ['chinese', 'Chinese (Simplified)', 'simplified', entry!.name, '中文', '简体', '中']) {
      await page.goto(STET_SOURCE)
      const box = picker(page)
      await box.click()
      await box.fill(query)
      await expect(page.getByRole('option'), `zh: ${query}`).toHaveText([entry!.name])
    }
    await page.goto(STET_SOURCE)
    const box = picker(page)
    await box.click()
    await box.fill('zh')
    await expect(page.getByRole('option').first()).toHaveText(entry!.name) // the exact code ranks first
    await page.getByRole('option', { name: entry!.name }).click()
    await expect(page.getByRole('heading', { name: '选择源语言' })).toBeVisible()
    await expect(page.locator('html')).toHaveAttribute('lang', 'zh')
    await expect(page.locator('html')).toHaveAttribute('dir', 'ltr')
  })

  test('typing a code and pressing Enter chooses it', async ({ page }) => {
    await page.goto(STET_SOURCE)
    const box = picker(page)
    await box.click()
    await box.fill('nl')
    await box.press('Enter')
    await expect(page.getByRole('heading', { name: 'Kies de brontaal' })).toBeVisible()
    await expect(page.locator('html')).toHaveAttribute('lang', 'nl')
    await expect(page.getByRole('listbox')).toHaveCount(0)
  })

  test('the keyboard alone: arrows, Home, End, Enter, Escape, and the ARIA roles', async ({ page }) => {
    await page.goto(STET_SOURCE)
    const box = picker(page)
    await expect(box).toHaveAttribute('aria-autocomplete', 'list')
    await expect(box).toHaveAttribute('aria-expanded', 'false')
    await box.focus() // focus opens the list, the current language is the highlighted option
    await expect(box).toHaveAttribute('aria-expanded', 'true')
    const list = page.getByRole('listbox', { name: 'Interface language' })
    await expect(list).toBeVisible()
    await expect(box).toHaveAttribute('aria-controls', (await list.getAttribute('id')) ?? '')
    const active = async () => (await page.locator(`#${await box.getAttribute('aria-activedescendant')}`).textContent())?.trim()
    expect(await active()).toBe('English')
    await expect(page.getByRole('option', { name: 'English' })).toHaveAttribute('aria-selected', 'true')

    const names = (await offered(page)).map((l) => l.name)
    await box.press('ArrowDown')
    expect(await active()).toBe(names[1])
    await box.press('ArrowDown')
    expect(await active()).toBe(names[2])
    await box.press('End')
    expect(await active()).toBe(names[names.length - 1])
    await box.press('ArrowDown') // stays on the last
    expect(await active()).toBe(names[names.length - 1])
    await box.press('Home')
    expect(await active()).toBe('English')
    await box.press('ArrowUp') // stays on the first
    expect(await active()).toBe('English')

    await box.press('Escape') // closes and leaves the language as it was
    await expect(list).toHaveCount(0)
    await expect(box).toHaveValue('English')
    await expect(page.getByRole('heading', { name: 'Select the source language' })).toBeVisible()

    await box.press('ArrowDown') // opens again
    await expect(list).toBeVisible()
    for (let i = 0; i < names.indexOf('Français'); i++) await box.press('ArrowDown')
    await box.press('Enter') // Français
    await expect(page.getByRole('heading', { name: 'Sélectionnez la langue source' })).toBeVisible()
    await expect(picker(page, "Langue de l'interface")).toHaveValue('Français')

    await page.reload()
    await expect(page.getByRole('heading', { name: 'Sélectionnez la langue source' })).toBeVisible()
  })

  test('Escape after typing puts the current language name back; leaving the field closes the list', async ({ page }) => {
    await page.goto(STET_SOURCE)
    const box = picker(page)
    await box.click()
    await box.fill('fra')
    await box.press('Escape')
    await expect(box).toHaveValue('English')
    await box.fill('fra')
    await page.getByRole('heading', { name: 'Select the source language' }).click() // click elsewhere
    await expect(page.getByRole('listbox')).toHaveCount(0)
    await expect(box).toHaveValue('English')
    await expect(page.locator('html')).toHaveAttribute('lang', 'en')
  })

  test.describe('a phone', () => {
    test.use({ viewport: { width: 360, height: 640 }, hasTouch: true })
    test('the picker fits the width, the list is inside the screen, and a tap chooses', async ({ page }) => {
      await page.goto(STET_SOURCE)
      const box = picker(page)
      const scrollWidth = () => page.evaluate(() => document.documentElement.scrollWidth)
      const before = await scrollWidth() // the page itself may be wider than a phone; opening the list must not make it wider
      await box.tap()
      const list = page.getByRole('listbox')
      await expect(list).toBeVisible()
      for (const el of [box, list]) {
        const b = await el.boundingBox()
        expect(b).not.toBeNull()
        expect(b!.x).toBeGreaterThanOrEqual(0)
        expect(b!.x + b!.width).toBeLessThanOrEqual(360)
      }
      expect(await scrollWidth()).toBeLessThanOrEqual(before)
      await page.getByRole('option', { name: 'Français' }).tap()
      await expect(page.getByRole('heading', { name: 'Sélectionnez la langue source' })).toBeVisible()
    })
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
      await pick(page, code, new RegExp(`^${NAMES[code]}`))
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
    await pick(page, 'fr', 'Français')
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
    await pick(page, 'fr', 'Français')
    await expect(picker(page, "Langue de l'interface")).toBeVisible() // the catalog has arrived
    await expect(page.getByRole('heading', { name: 'Select the source language' })).toBeVisible()
    await expect(page.getByRole('heading', { name: 'Langue source', level: 2 })).toBeVisible()
  })

  test('the picker offers nothing the server cannot read: a catalog that is empty leaves English', async ({ page }) => {
    await page.route('**/l10n/web/catalog/nl', (route) => route.fulfill({ json: { requested: 'nl', language: 'en', approval: 'draft', version: '0', messages: {} } }))
    await page.goto(STET_SOURCE)
    await pick(page, 'nl', 'Nederlands')
    await page.waitForTimeout(500)
    await expect(page.getByRole('heading', { name: 'Select the source language' })).toBeVisible()
  })

  test("DOC's own pages: language selection, books, resources and review change language without a reload, and English comes back", async ({ page }) => {
    test.setTimeout(240_000)
    await page.goto(DOC_LANGUAGES)
    await expect(page.getByRole('heading', { name: 'Select up to 2 languages' })).toBeVisible()
    await expect(picker(page)).toHaveValue('English')
    await page.evaluate(() => ((window as unknown as { marker: string }).marker = 'same page'))

    // 1 language selection
    await pick(page, 'fra', 'Français')
    await expect(page.getByRole('heading', { name: "Choisissez jusqu'à 2 langues" })).toBeVisible()
    await expect(page.locator('html')).toHaveAttribute('lang', 'fr')
    await expect(page.getByLabel('Rechercher des langues passerelles')).toBeVisible()
    await expect(page.getByRole('button', { name: 'Langue passerelle', exact: true })).toBeVisible()
    await expect(page.getByRole('button', { name: 'Retour' })).toBeDisabled()
    await expect(page.getByRole('heading', { name: 'Vos sélections' })).toBeVisible() // the basket
    await expect(page.getByText("Vos sélections apparaîtront ici dès qu'une langue sera choisie")).toBeVisible()
    await expect(page.getByText('Version du système :')).toBeVisible() // the page footer
    await page.getByText('Tiếng Việt (Vietnamese)').click() // a language name is data: as the API sent it
    await page.getByRole('button', { name: 'Suivant' }).click()

    // 2 books
    await expect(page.getByRole('heading', { name: 'Choisissez des livres' })).toBeVisible()
    await expect(page.getByPlaceholder('Rechercher des livres du NT')).toBeVisible({ timeout: 90_000 })
    await expect(page.getByRole('button', { name: 'Ancien Testament' })).toBeVisible()
    await expect(page.getByText('Tout sélectionner')).toBeVisible()
    await expect(page.getByRole('heading', { name: 'Livre', exact: true })).toBeVisible() // the basket
    await page.getByText('Ga-la-ti').click()
    await page.getByRole('button', { name: 'Suivant' }).click()

    // 3 resources
    await expect(page.getByRole('heading', { name: 'Choisissez vos ressources' })).toBeVisible()
    await expect(page.getByText('Tout sélectionner').first()).toBeVisible({ timeout: 90_000 })
    await expect(page.getByRole('heading', { name: 'Ressource', exact: true })).toBeVisible()
    // a generic resource type is named in the page's language (the French draft of `doc_resource_type_ulb`), by its code; a Bible's own title stays as the server gives it
    await expect(page.getByText('Unlocked Literal Bible')).toHaveCount(0)
    await page.getByText('Bible littérale déverrouillée').first().click({ timeout: 60_000 })
    await page.getByRole('button', { name: 'Suivant' }).click()

    // 4 review
    await expect(page.getByRole('heading', { name: 'Générer le document' })).toBeVisible()
    await expect(page.getByRole('heading', { name: 'Type de fichier' })).toBeVisible()
    await expect(page.getByText('Entrelacer le contenu par livre')).toBeVisible()
    await expect(page.getByRole('button', { name: 'Générer le fichier' })).toBeVisible()
    await expect(page.getByRole('heading', { name: 'Notification' })).toBeVisible()
    expect(await page.evaluate(() => (window as unknown as { marker: string }).marker)).toBe('same page') // no reload on the way

    await pick(page, 'engl', 'English', "Langue de l'interface")
    await expect(page.getByRole('heading', { name: 'Generate document' })).toBeVisible()
    await expect(page.getByRole('button', { name: 'Generate File' })).toBeVisible()
    await expect(page.locator('html')).toHaveAttribute('lang', 'en')
  })

  test("DOC's own page: the choice is kept after a reload and the picker is DOC's own, not the Passages one", async ({ page }) => {
    await page.goto(DOC_LANGUAGES)
    await pick(page, 'nederl', 'Nederlands')
    await expect(page.getByRole('heading', { name: 'Kies maximaal 2 talen' })).toBeVisible()
    await expect(page.locator('html')).toHaveAttribute('lang', 'nl')
    await page.reload()
    await expect(page.getByRole('heading', { name: 'Kies maximaal 2 talen' })).toBeVisible()
    await expect(page.getByRole('combobox')).toHaveValue('Nederlands')
    await expect(page.getByRole('button', { name: 'Volgende' })).toBeDisabled() // nothing chosen yet: Next is the disabled one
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

/** What a tab group looks like: for each button its size, whether its text is inside it, and whether it scrolls (overflow) either way. */
async function tabs(page: Page, group = page.locator('[role="group"]:has(> button)').first()) {
  await expect(group).toBeVisible()
  return group.evaluate((g) => {
    const gr = g.getBoundingClientRect()
    return [...g.querySelectorAll('button')].map((b) => {
      const r = b.getBoundingClientRect()
      const range = document.createRange()
      range.selectNodeContents(b)
      const t = range.getBoundingClientRect()
      return {
        text: (b.textContent ?? '').trim(),
        width: r.width,
        height: r.height,
        right: r.right,
        groupRight: gr.right,
        textInside: t.left >= r.left - 0.5 && t.right <= r.right + 0.5 && t.top >= r.top - 0.5 && t.bottom <= r.bottom + 0.5,
        scrolls: b.scrollWidth > b.clientWidth || b.scrollHeight > b.clientHeight
      }
    })
  })
}

for (const [name, url] of [
  ['Passages', PASSAGES_LANGUAGE],
  ['STET', STET_SOURCE],
  ["DOC's own languages page", DOC_LANGUAGES]
] as const) {
  for (const width of [640, 1200]) {
    test.describe(`${name}, ${width} px wide`, () => {
      test.skip(EXPECTED !== 'draft', 'the switch is `required` in this run')
      test.use({ viewport: { width, height: 800 } })

      test('the Gateway and Heart tabs hold their labels in Indonesian (two words) and stay as they were in English', async ({ page }) => {
        await page.goto(url)
        // English: the old size, to the pixel
        for (const b of await tabs(page)) {
          expect([b.width, b.height], `English "${b.text}"`).toEqual([144, 40])
          expect(b.scrolls).toBe(false)
        }
        await pick(page, 'id', /^Bahasa/)
        await expect(page.getByRole('button', { name: 'Bahasa gerbang' })).toBeVisible()
        for (const heart of [false, true]) {
          if (heart) await page.getByRole('button', { name: 'Bahasa hati' }).click()
          const list = await tabs(page)
          expect(list.map((b) => b.text)).toEqual(['Bahasa gerbang', 'Bahasa hati'])
          for (const b of list) {
            expect(b.textInside, `"${b.text}" is inside its tab`).toBe(true)
            expect(b.scrolls, `"${b.text}" does not overflow its tab`).toBe(false)
            expect(b.right, `"${b.text}" is inside the screen`).toBeLessThanOrEqual(width)
            expect(b.width, `"${b.text}" is not narrower than the English tab`).toBeGreaterThanOrEqual(144)
          }
          expect(list[0].height, 'the two tabs are as tall as each other').toBeCloseTo(list[1].height, 0)
          expect(list[0].width, 'the two tabs are as wide as each other').toBeCloseTo(list[1].width, 0)
        }
      })
    })
  }
}

// Every drafted language: the Gateway and Heart tabs on the three language pages, in draft mode. The list is the catalog directory (the CI job passes it as DRAFT_LANGUAGES, the same
// way it does for `required`), so a new language is covered when its draft file is added. The same assertions as the Indonesian test above, for each language; a label may wrap onto
// two lines (the tab grows), it may not leave its tab, scroll inside it, push the tab group off the screen or make the page wider than English tabs would.
const TAB_WIDTHS = [640, 1200]
for (const code of DRAFTED) {
  for (const [name, url] of [
    ['Passages', PASSAGES_LANGUAGE],
    ['STET', STET_SOURCE],
    ["DOC's own languages page", DOC_LANGUAGES]
  ] as const) {
    test.describe(`tab fit, ${code}, ${name}`, () => {
      test.skip(EXPECTED !== 'draft', 'the switch is `required` in this run')

      test(`the Gateway and Heart tabs hold their labels at 640 and 1200 px, the page is no wider than English`, async ({ page, context }) => {
        const served = (await (await page.request.get(`${API}/l10n/web/catalog/${code}`)).json()) as { messages: Record<string, string> }
        const gateway = served.messages['common_gateway']
        const heart = served.messages['common_heart']
        expect(gateway && heart, `${code}: the API serves both tab labels`).toBeTruthy()
        await context.addInitScript((c) => localStorage.setItem('doc.interface_language', c), code)
        await page.setViewportSize({ width: 1200, height: 800 })
        await page.goto(url)
        await expect(page.getByRole('button', { name: gateway, exact: true })).toBeVisible()
        const widest: string[] = []
        for (const width of TAB_WIDTHS) {
          await page.setViewportSize({ width, height: 800 })
          for (const isHeart of [false, true]) {
            if (isHeart) await page.getByRole('button', { name: heart, exact: true }).click()
            const list = await tabs(page)
            const what = `${code} ${name} ${width} px${isHeart ? ' (Heart tab active)' : ''}`
            expect(list.map((b) => b.text), what).toEqual([gateway, heart])
            for (const b of list) {
              expect(b.textInside, `${what}: "${b.text}" is inside its tab`).toBe(true)
              expect(b.scrolls, `${what}: "${b.text}" does not overflow its tab`).toBe(false)
              expect(b.right, `${what}: "${b.text}" is inside the screen`).toBeLessThanOrEqual(width)
              expect(b.groupRight, `${what}: the tab group is inside the screen`).toBeLessThanOrEqual(width)
              expect(b.width, `${what}: "${b.text}" is not narrower than the English tab`).toBeGreaterThanOrEqual(144)
            }
            expect(list[0].height, `${what}: the two tabs are as tall as each other`).toBeCloseTo(list[1].height, 0)
            expect(list[0].width, `${what}: the two tabs are as wide as each other`).toBeCloseTo(list[1].width, 0)
            // the page is no wider because of these two labels: swap in the English words, measure, put the language's words back
            const wide = await page.locator('[role="group"]:has(> button)').first().evaluate((g, english) => {
              const buttons = [...g.querySelectorAll('button')]
              const mine = buttons.map((b) => b.textContent)
              const scroll = () => document.documentElement.scrollWidth
              const withLabels = scroll()
              buttons.forEach((b, i) => (b.textContent = english[i]))
              const withEnglish = scroll()
              buttons.forEach((b, i) => (b.textContent = mine[i]))
              return { withLabels, withEnglish }
            }, ['Gateway', 'Heart'])
            expect(wide.withLabels, `${what}: the page is no wider than with the English labels (${wide.withEnglish})`).toBeLessThanOrEqual(Math.max(wide.withEnglish, width))
            widest.push(`${width}px${isHeart ? ' heart' : ''}: ${list.map((b) => `${Math.round(b.width)}x${Math.round(b.height)}`).join(' ')}`)
          }
        }
        test.info().annotations.push({ type: 'tab sizes', description: widest.join(' | ') })
        console.log(`TABFIT ${code} ${name}: ${widest.join(' | ')}`)
      })

      test(`the filter menu's radio labels fit their rows at 360 px`, async ({ page, context }) => {
        // The rows are `min-h-[48px]`: a label that wraps to two lines (Cebuano "Mga pinulongan sa ganghaan" at 360 px) makes its row taller instead of spilling out of it.
        await context.addInitScript((c) => localStorage.setItem('doc.interface_language', c), code)
        await page.setViewportSize({ width: 360, height: 640 })
        await page.goto(url)
        await expect(page.locator('[role="group"]:has(> button)')).toBeHidden()
        const filter = page.locator('div.flex.sm\\:hidden > button').first()
        await expect(filter).toBeVisible()
        await filter.click()
        const measured: string[] = []
        const problems: string[] = []
        for (const id of ['show-gateway-radio-button', 'show-heart-radio-button']) {
          const fits = await page.locator(`#${id}`).evaluate((input) => {
            const row = input.parentElement!.getBoundingClientRect()
            const span = input.parentElement!.querySelector('span')!
            const range = document.createRange()
            range.selectNodeContents(span)
            const t = range.getBoundingClientRect()
            return {
              text: span.textContent ?? '',
              textInside: t.left >= row.left - 0.5 && t.right <= row.right + 0.5 && t.bottom <= row.bottom + 0.5,
              rowRight: row.right,
              rowWidth: row.width,
              rowHeight: row.height,
              textWidth: t.width,
              textHeight: t.height
            }
          })
          measured.push(`${id}: "${fits.text}" text ${Math.round(fits.textWidth)}x${Math.round(fits.textHeight)} in row ${Math.round(fits.rowWidth)}x${Math.round(fits.rowHeight)}`)
          if (!fits.textInside) problems.push(`${id} text is outside its row`)
          if (fits.rowRight > 360) problems.push(`${id} row ends at ${fits.rowRight}, past the 360 px screen`)
        }
        console.log(`FILTERFIT ${code} ${name}: ${measured.join(' | ')}`)
        expect(problems, `${code} ${name} 360 px: ${measured.join(' | ')}`).toEqual([])
      })
    })
  }
}

test.describe('the tabs on a phone (360 px)', () => {
  test.skip(EXPECTED !== 'draft', 'the switch is `required` in this run')
  test.use({ viewport: { width: 360, height: 640 }, hasTouch: true })

  for (const [name, url] of [
    ['Passages', PASSAGES_LANGUAGE],
    ['STET', STET_SOURCE],
    ["DOC's own languages page", DOC_LANGUAGES]
  ] as const) {
    test(`${name}: no tabs under 640 px; the filter menu says Gateway and Heart in Indonesian and its labels fit their rows`, async ({ page }) => {
      await page.goto(url)
      await pick(page, 'id', /^Bahasa/)
      const filter = page.locator('div.flex.sm\\:hidden > button').first() // the blue square: the filter menu
      await expect(filter).toBeVisible()
      await expect(page.locator('[role="group"]:has(> button)')).toBeHidden()
      await filter.tap()
      for (const id of ['show-gateway-radio-button', 'show-heart-radio-button']) {
        const fits = await page.locator(`#${id}`).evaluate((input) => {
          const row = input.parentElement!.getBoundingClientRect()
          const span = input.parentElement!.querySelector('span')!
          const range = document.createRange()
          range.selectNodeContents(span)
          const t = range.getBoundingClientRect()
          return { textInside: t.left >= row.left - 0.5 && t.right <= row.right + 0.5 && t.bottom <= row.bottom + 0.5, rowRight: row.right }
        })
        expect(fits.textInside, id).toBe(true)
        expect(fits.rowRight, id).toBeLessThanOrEqual(360)
      }
    })
  }
})

// The Books page's Old / New Testament tabs (DOC's own page): the same rule as the Gateway / Heart tabs.
for (const width of [640, 1200]) {
  test.describe(`DOC's books page, ${width} px wide`, () => {
    test.skip(EXPECTED !== 'draft', 'the switch is `required` in this run')
    test.use({ viewport: { width, height: 800 } })

    test('the Old and New Testament tabs hold their labels in Indonesian and a made-up long one, the search box stays on screen, and English is as it was', async ({ page }) => {
      test.setTimeout(240_000)
      await page.goto(DOC_LANGUAGES)
      await page.getByText('Tiếng Việt (Vietnamese)').click()
      await page.getByRole('button', { name: 'Next' }).click()
      await expect(page.getByPlaceholder('Search NT books')).toBeVisible({ timeout: 90_000 })

      const group = page.locator('#filter-ot-books, #filter-nt-books').locator('xpath=ancestor::label/following-sibling::div[@role="group"]')
      /** The tabs, the search box and the page, measured together. */
      async function check(what: string) {
        const list = await tabs(page, group)
        const box = await page.locator('#filter-ot-books, #filter-nt-books').evaluate((e) => {
          const r = e.getBoundingClientRect()
          return { left: r.left, right: r.right, width: r.width }
        })
        // The tab row (the search box and the tabs): inside the screen, and no scrolling of its own
        const row = await group.evaluate((g) => {
          const r = g.parentElement!
          const rr = r.getBoundingClientRect()
          return { right: rr.right, scrolls: r.scrollWidth > r.clientWidth }
        })
        expect(row.right, `${what}: the tab row ends on screen`).toBeLessThanOrEqual(width)
        expect(row.scrolls, `${what}: the tab row does not scroll`).toBe(false)
        // The whole page is wider than a 640 px screen in English already (the footer's Back / Next buttons, not the tabs): not asserted here. Nothing of the tab row may be past the screen:
        const past = await page.evaluate(
          () => [...document.querySelectorAll('input[type=search], [role=group], [role=group] *')].filter((e) => e.getBoundingClientRect().right > window.innerWidth + 0.5).length
        )
        expect(past, `${what}: no part of the search box or the tabs is past the screen`).toBe(0)
        return list
      }

      // English: one line, 40 px high, as before
      for (const b of await check('English')) {
        expect(b.height, `English "${b.text}" is one line`).toBe(40)
        expect(b.text).toMatch(/Testament$/)
      }

      await pick(page, 'id', /^Bahasa/)
      await expect(page.getByPlaceholder('Cari kitab PB')).toBeVisible()
      for (const ot of [false, true]) {
        if (ot) await page.getByRole('button', { name: 'Perjanjian Lama' }).click()
        const list = await check(ot ? 'id, Old Testament shown' : 'id, New Testament shown')
        expect(list.map((b) => b.text)).toEqual(['Perjanjian Lama', 'Perjanjian Baru'])
      }

      // a made-up long label, put in place directly (the text is not in any catalog)
      await group.evaluate((g) => {
        const [a, b] = [...g.querySelectorAll('button')]
        a.textContent = 'Perjanjian Lama dan kitab-kitab sejarahnya'
        b.textContent = 'Perjanjian Baru'
      })
      const long = await check('a long made-up label')
      expect(long[0].height, 'the long label wraps: the tab is taller than 40 px').toBeGreaterThan(40)
      await group.evaluate((g) => {
        const [a] = [...g.querySelectorAll('button')]
        a.textContent = 'Perjanjianlamadankitabkitabsejarahnyaadalahsangatpanjang' // one word with no break point
      })
      await check('a long made-up word')
    })
  })
}

// The Books page's Old / New Testament tabs in every drafted language (the list is the catalog directory, as for the tab-fit test above), at 640 and 1200 px. The same checks as the Indonesian
// test (the tab row ends on screen, does not scroll, nothing of the search box or tabs is past the screen) and the tab-fit test's per-tab ones (text inside its tab, no overflow inside the tab,
// tab inside the screen, not narrower than the 144 px English tab, both tabs as tall as each other). A label may wrap onto two lines; the tab grows.
for (const code of DRAFTED) {
  test.describe(`books tabs, ${code}`, () => {
    test.skip(EXPECTED !== 'draft', 'the switch is `required` in this run')

    test('the Old and New Testament tabs hold their labels at 640 and 1200 px', async ({ page }) => {
      test.setTimeout(240_000)
      const served = (await (await page.request.get(`${API}/l10n/web/catalog/${code}`)).json()) as { messages: Record<string, string> }
      const old = served.messages['doc_old_testament']
      const nu = served.messages['doc_new_testament']
      expect(old && nu, `${code}: the API serves both testament labels`).toBeTruthy()
      const name = (await offered(page)).find((l) => l.code === code)!.name
      await page.setViewportSize({ width: 1200, height: 800 })
      await page.goto(DOC_LANGUAGES)
      await page.getByText('Tiếng Việt (Vietnamese)').click()
      await page.getByRole('button', { name: 'Next' }).click()
      await expect(page.getByPlaceholder('Search NT books')).toBeVisible({ timeout: 90_000 })
      const box = picker(page)
      await box.click()
      await box.fill(name)
      await page.getByRole('option', { name }).click()
      await expect(page.locator('html')).toHaveAttribute('lang', code)
      const group = page.locator('#filter-ot-books, #filter-nt-books').locator('xpath=ancestor::label/following-sibling::div[@role="group"]')
      await expect(group.getByRole('button', { name: old, exact: true })).toBeVisible()

      const widest: string[] = []
      for (const width of TAB_WIDTHS) {
        await page.setViewportSize({ width, height: 800 })
        for (const showOld of [false, true]) {
          if (showOld) await group.getByRole('button', { name: old, exact: true }).click()
          const what = `${code} books ${width} px (${showOld ? 'Old' : 'New'} Testament shown)`
          const list = await tabs(page, group)
          expect(list.map((b) => b.text), what).toEqual([old, nu])
          for (const b of list) {
            expect(b.textInside, `${what}: "${b.text}" is inside its tab`).toBe(true)
            expect(b.scrolls, `${what}: "${b.text}" does not overflow its tab`).toBe(false)
            expect(b.right, `${what}: "${b.text}" is inside the screen`).toBeLessThanOrEqual(width)
            expect(b.groupRight, `${what}: the tab group is inside the screen`).toBeLessThanOrEqual(width)
            expect(b.width, `${what}: "${b.text}" is not narrower than the English tab`).toBeGreaterThanOrEqual(144)
          }
          expect(list[0].height, `${what}: the two tabs are as tall as each other`).toBeCloseTo(list[1].height, 0)
          const row = await group.evaluate((g) => {
            const r = g.parentElement!
            return { right: r.getBoundingClientRect().right, scrolls: r.scrollWidth > r.clientWidth }
          })
          expect(row.right, `${what}: the tab row ends on screen`).toBeLessThanOrEqual(width)
          expect(row.scrolls, `${what}: the tab row does not scroll`).toBe(false)
          const past = await page.evaluate(
            () => [...document.querySelectorAll('input[type=search], [role=group], [role=group] *')].filter((e) => e.getBoundingClientRect().right > window.innerWidth + 0.5).length
          )
          expect(past, `${what}: no part of the search box or the tabs is past the screen`).toBe(0)
          widest.push(`${width}px ${showOld ? 'old' : 'new'}: ${list.map((b) => `${Math.round(b.width)}x${Math.round(b.height)}`).join(' ')}`)
        }
      }
      test.info().annotations.push({ type: 'tab sizes', description: widest.join(' | ') })
      console.log(`BOOKSTABS ${code} "${old}" / "${nu}": ${widest.join(' | ')}`)
    })
  })
}

// The Books page's own phone filter menu (the blue square under 640 px) in every drafted language, at 360 px: the radio rows are `min-h-[48px]`, so a label that wraps to two lines grows its row.
// The same measurement as the language pages' FILTERFIT test: the label's text lies inside its row, the row ends on the screen. Measured sizes are in the failure message. Both testaments are
// checked (the menu has a pair of rows for each, with different ids: four rows in all, the four whose class this test guards).
for (const code of DRAFTED) {
  test.describe(`books filter menu, ${code}`, () => {
    test.skip(EXPECTED !== 'draft', 'the switch is `required` in this run')

    test('the filter menu rows hold their labels at 360 px', async ({ page }) => {
      test.setTimeout(240_000)
      const name = (await offered(page)).find((l) => l.code === code)!.name
      await page.setViewportSize({ width: 1200, height: 800 })
      await page.goto(DOC_LANGUAGES)
      await page.getByText('Tiếng Việt (Vietnamese)').click()
      await page.getByRole('button', { name: 'Next' }).click()
      await expect(page.getByPlaceholder('Search NT books')).toBeVisible({ timeout: 90_000 })
      const box = picker(page)
      await box.click()
      await box.fill(name)
      await page.getByRole('option', { name }).click()
      await expect(page.locator('html')).toHaveAttribute('lang', code)
      await page.setViewportSize({ width: 360, height: 640 })
      const filter = page.locator('div.flex.sm\\:hidden > button').first()
      await expect(filter).toBeVisible()
      await filter.click()
      const measured: string[] = []
      const problems: string[] = []
      // The page starts on the New Testament; choosing the Old Testament row (its radio is `show-gateway-radio-button`) swaps the menu for the other branch's rows (`show-ot` / `show-nt`).
      for (const [shown, ids] of [
        ['New Testament shown', ['show-gateway-radio-button', 'show-heart-radio-button']],
        ['Old Testament shown', ['show-ot-radio-button', 'show-nt-radio-button']]
      ] as const) {
        for (const id of ids) {
          await expect(page.locator(`#${id}`), `${shown}: the row ${id} is in the menu`).toBeVisible()
          const fits = await page.locator(`#${id}`).evaluate((el) => {
            const row = el.parentElement!.getBoundingClientRect()
            const span = el.parentElement!.querySelector('span')!
            const range = document.createRange()
            range.selectNodeContents(span)
            const t = range.getBoundingClientRect()
            return {
              text: span.textContent ?? '',
              textInside: t.left >= row.left - 0.5 && t.right <= row.right + 0.5 && t.bottom <= row.bottom + 0.5,
              rowRight: row.right,
              rowWidth: row.width,
              rowHeight: row.height,
              textWidth: t.width,
              textHeight: t.height
            }
          })
          measured.push(`${shown} ${id}: "${fits.text}" text ${Math.round(fits.textWidth)}x${Math.round(fits.textHeight)} in row ${Math.round(fits.rowWidth)}x${Math.round(fits.rowHeight)}`)
          if (!fits.textInside) problems.push(`${shown} ${id} text is outside its row`)
          if (fits.rowRight > 360) problems.push(`${shown} ${id} row ends at ${fits.rowRight}, past the 360 px screen`)
        }
        if (shown === 'New Testament shown') await page.locator('#show-gateway-radio-button').click()
      }
      console.log(`BOOKSFILTERFIT ${code} ${name}: ${measured.join(' | ')}`)
      expect(problems, `${code} ${name} books filter menu 360 px: ${measured.join(' | ')}`).toEqual([])
    })
  })
}

// The wizard pages must not scroll sideways (the document is no wider than the screen). Two causes made them do so, both fixed in frontend/: the layout's footer was `width: 100%` plus a
// 12 px left margin (12 px too wide at every width), and the breadcrumb row (Back, four numbered steps with their names, Next) was about 790 px wide from 640 px up, so the Back / Next buttons
// sat past the screen (the step names are now shown from 1024 px up; below that the numbers stay).
for (const width of [360, 640, 1200, 1440]) {
  test.describe(`DOC's own pages do not scroll sideways, ${width} px wide`, () => {
    test.skip(EXPECTED !== 'draft', 'the switch is `required` in this run')
    test.use({ viewport: { width, height: 800 } })

    test('the language selection and the books page are no wider than the screen, in English and in Indonesian', async ({ page }) => {
      test.setTimeout(240_000)
      /** The document's width, and what is past the screen when it is wider. */
      async function check(what: string) {
        const wide = await page.evaluate(() => ({
          scroll: document.documentElement.scrollWidth,
          past: [...document.body.querySelectorAll('*')]
            .filter((e) => e.getBoundingClientRect().width > 0 && e.getBoundingClientRect().right > document.documentElement.clientWidth + 0.5)
            .slice(0, 8)
            .map((e) => `${e.tagName.toLowerCase()}.${String(e.getAttribute('class') ?? '').slice(0, 40)} ${Math.round(e.getBoundingClientRect().right)}`)
        }))
        expect(wide.scroll, `${what}: the page scrolls sideways; past the screen: ${wide.past.join(' | ')}`).toBeLessThanOrEqual(width)
      }

      await page.goto(DOC_LANGUAGES)
      await expect(page.getByText('Tiếng Việt (Vietnamese)')).toBeVisible({ timeout: 90_000 })
      await check('languages, English')
      await page.getByText('Tiếng Việt (Vietnamese)').click()
      await page.locator('button.next-button:visible').click()
      await expect(page.getByPlaceholder('Search NT books')).toBeVisible({ timeout: 90_000 })
      await check('books, English')

      await pick(page, 'id', /^Bahasa/)
      await expect(page.getByPlaceholder('Cari kitab PB')).toBeVisible()
      await check('books, Indonesian')
    })
  })
}

// The Passages and the STET wizards have their own copies of the wizard row and the basket (frontend-passages/src/lib/passages, frontend-stet/src/lib/stet; the DOC frontend has a third pair). The CI
// Passages and STET Playwright jobs (DOC's own frontend/tests/e2e files) assert no widths, so the width of these pages is checked here, where the job runs against the real stack. Two things made them
// scroll sideways or clip: the row (Back, three numbered steps with their names, Next) was past the screen at 640 px (665 px wide: the Next button), and the "Your Selections" basket (a third of the
// width from 640 px) clipped its Edit button below about 800 px. The step names are now shown from 1024 px up (below that the numbers stay, the names stay for screen readers) and the basket's heading
// row wraps.
const WIZARDS = [
  { name: 'Passages', start: PASSAGES_LANGUAGE },
  { name: 'STET', start: STET_SOURCE }
] as const

/** The document's width, and what is past the screen when it is wider. */
async function widthOf(page: Page) {
  return page.evaluate(() => ({
    scroll: document.documentElement.scrollWidth,
    past: [...document.body.querySelectorAll('*')]
      .filter((e) => e.getBoundingClientRect().width > 0 && e.getBoundingClientRect().right > document.documentElement.clientWidth + 0.5)
      .slice(0, 8)
      .map((e) => `${e.tagName.toLowerCase()}.${String(e.getAttribute('class') ?? '').slice(0, 40)} ${Math.round(e.getBoundingClientRect().right)}`)
  }))
}

/** The basket's Edit buttons that are shown: each one's right edge, and the right edge of what shows it (the screen, or the nearest box that clips). */
async function editButtons(page: Page) {
  return page.evaluate(() => {
    const screen = document.documentElement.clientWidth
    return [...document.querySelectorAll('button')]
      .filter((b) => (b.textContent ?? '').trim() === 'Edit' && b.getBoundingClientRect().width > 0)
      .map((b) => {
        let visibleTo = screen
        for (let p = b.parentElement; p; p = p.parentElement) {
          if (getComputedStyle(p).overflowX !== 'visible') visibleTo = Math.min(visibleTo, p.getBoundingClientRect().right)
        }
        const r = b.getBoundingClientRect()
        return { left: r.left, right: r.right, visibleTo, screen }
      })
  })
}

for (const width of [360, 640, 1200, 1440]) {
  test.describe(`The Passages and STET pages do not scroll sideways, ${width} px wide`, () => {
    test.skip(EXPECTED !== 'draft', 'the switch is `required` in this run')
    test.use({ viewport: { width, height: 800 } })

    for (const wizard of WIZARDS) {
      test(`${wizard.name}: both pages of the wizard are no wider than the screen, in English and in Indonesian`, async ({ page }) => {
        test.setTimeout(240_000)
        async function check(what: string) {
          const wide = await widthOf(page)
          expect(wide.scroll, `${wizard.name}, ${what}: the page scrolls sideways; past the screen: ${wide.past.join(' | ')}`).toBeLessThanOrEqual(width)
        }
        await page.goto(wizard.start)
        await expect(page.getByText('Tiếng Việt (Vietnamese)')).toBeVisible({ timeout: 90_000 })
        await check('language page, English')
        await page.getByText('Tiếng Việt (Vietnamese)').click()
        await check('language page with a language chosen, English')
        await page.locator('button.next-button:visible').click()
        await page.waitForURL((u) => u.pathname !== new URL(wizard.start).pathname, { timeout: 90_000 }) // the second page
        await check('second page, English')

        await pick(page, 'id', /^Bahasa/)
        await expect(page.locator('html')).toHaveAttribute('lang', 'id')
        await check('second page, Indonesian')
      })
    }
  })
}

for (const width of [640, 700]) {
  test.describe(`The basket's Edit button is inside the screen, ${width} px wide`, () => {
    test.skip(EXPECTED !== 'draft', 'the switch is `required` in this run')
    test.use({ viewport: { width, height: 800 } })

    /** Every Edit button shown ends inside the screen and inside the box that clips it. */
    async function inside(page: Page, what: string) {
      await expect.poll(async () => (await editButtons(page)).length, { message: `${what}: an Edit button is shown`, timeout: 30_000 }).toBeGreaterThan(0)
      for (const b of await editButtons(page)) {
        expect(b.left, `${what}: Edit starts on screen`).toBeGreaterThanOrEqual(0)
        expect(b.right, `${what}: Edit ends on screen`).toBeLessThanOrEqual(b.screen + 0.5)
        expect(b.right, `${what}: Edit is not clipped by its basket (${b.visibleTo})`).toBeLessThanOrEqual(b.visibleTo + 0.5)
      }
    }

    for (const wizard of WIZARDS) {
      test(`${wizard.name}: the Edit buttons are whole`, async ({ page }) => {
        test.setTimeout(240_000)
        await page.goto(wizard.start)
        await expect(page.getByText('Tiếng Việt (Vietnamese)')).toBeVisible({ timeout: 90_000 })
        await inside(page, `${wizard.name} language page`)
        await page.getByText('Tiếng Việt (Vietnamese)').click()
        await page.locator('button.next-button:visible').click()
        await page.waitForURL((u) => u.pathname !== new URL(wizard.start).pathname, { timeout: 90_000 }) // the second page
        await inside(page, `${wizard.name} second page`)
      })
    }

    test("DOC's own books page: the Edit buttons are whole", async ({ page }) => {
      test.setTimeout(240_000)
      await page.goto(DOC_LANGUAGES)
      await expect(page.getByText('Tiếng Việt (Vietnamese)')).toBeVisible({ timeout: 90_000 })
      await page.getByText('Tiếng Việt (Vietnamese)').click()
      await page.locator('button.next-button:visible').click()
      await expect(page.getByPlaceholder('Search NT books')).toBeVisible({ timeout: 90_000 })
      await inside(page, "DOC's books page")
    })
  })
}

// The resource types page (DOC's own, `frontend/src/routes/resource_types`) shows the name of a generic resource type in the page's language, by its code, and the choice of
// Translation Notes against Condensed Translation Notes goes by the code too. The page's data calls are stubbed (the list of resource types, so the codes are the ones the test
// knows, and the interface languages and the Chinese catalog, a fixture of the ten `doc_resource_type_*` names as the Chinese draft has them), so the test does not depend on the data of the day or on the
// approval switch of the stack; the real Chinese and Urdu drafts are checked by the Rust catalog tests and by the manual list of the task report.
test.describe('the resource types page names the types in the language of the page', () => {
  const ZH: Record<string, string> = {
    common_language_name: '简体中文',
    common_language_english_name: 'Chinese (Simplified)',
    doc_resource_type_tn: '翻译注释',
    doc_resource_type_tn_condensed: '精简版翻译注释',
    doc_resource_type_tq: '翻译问题',
    doc_resource_type_tw: '翻译词汇'
  }
  // the server's answer: English names, and the Chinese Bible with its own title
  const TYPES = [
    ['tn-condensed', 'Condensed Translation Notes'],
    ['tn', 'Translation Notes'],
    ['tq', 'Translation Questions'],
    ['tw', 'Translation Words'],
    ['cuv', '新标点和合本']
  ]

  async function stub(page: Page) {
    await page.route('**/l10n/web/languages', (route) =>
      route.fulfill({ json: { approval: 'draft', languages: [{ code: 'en', name: 'English', english_name: 'English' }, { code: 'zh', name: '简体中文', english_name: 'Chinese (Simplified)' }] } })
    )
    await page.route('**/l10n/web/catalog/zh**', (route) => route.fulfill({ json: { requested: 'zh', language: 'zh', approval: 'draft', version: 'fixture', messages: ZH } }))
    await page.route('**/resource_types/vi/**', (route) => route.fulfill({ json: TYPES }))
  }

  /** The checkbox of the type with this code (the code is the span at the end of the row). */
  const box = (page: Page, code: string) => page.locator('label[for^=lang0-resourcetype-]', { has: page.getByText(code, { exact: true }) }).locator('input[type=checkbox]')
  const row = (page: Page, code: string) => page.locator('label[for^=lang0-resourcetype-]', { has: page.getByText(code, { exact: true }) })

  test('Chinese names by code, the two notes exclude each other by code, a Bible keeps its own title, and English comes back', async ({ page }) => {
    test.setTimeout(240_000)
    await stub(page)
    await page.goto(DOC_LANGUAGES)
    await expect(page.getByText('Tiếng Việt (Vietnamese)')).toBeVisible({ timeout: 90_000 })
    await page.getByText('Tiếng Việt (Vietnamese)').click()
    await page.locator('button.next-button:visible').click()
    await expect(page.getByPlaceholder('Search NT books')).toBeVisible({ timeout: 90_000 })
    await page.locator('input[type=checkbox]').first().check({ timeout: 90_000 })
    await page.locator('button.next-button:visible').click()
    await page.waitForURL('**/resource_types', { timeout: 90_000 })

    // English: the server's names
    await expect(row(page, 'tn')).toContainText('Translation Notes')
    await expect(row(page, 'tn-condensed')).toContainText('Condensed Translation Notes')

    // Chinese: the names of the catalog by code, the Bible's own title as the server gives it
    await pick(page, 'chinese', /简体中文/)
    await expect(row(page, 'tn')).toContainText('翻译注释')
    await expect(row(page, 'tn')).not.toContainText('Translation Notes')
    await expect(row(page, 'tn-condensed')).toContainText('精简版翻译注释')
    await expect(row(page, 'tq')).toContainText('翻译问题')
    await expect(row(page, 'tw')).toContainText('翻译词汇')
    await expect(row(page, 'cuv')).toContainText('新标点和合本')
    await expect(page.locator('label[for^=lang0-resourcetype-]')).toHaveCount(5) // the order of the server's list is kept

    // the exclusion, with no English name on the page
    await box(page, 'tn').check()
    await box(page, 'tn-condensed').check()
    await expect(box(page, 'tn-condensed')).toBeChecked()
    await expect(box(page, 'tn')).not.toBeChecked()
    await box(page, 'tn').check()
    await expect(box(page, 'tn')).toBeChecked()
    await expect(box(page, 'tn-condensed')).not.toBeChecked()
    // the basket shows the Chinese name of what is selected
    await expect(page.getByText('翻译注释 (vi)')).toBeVisible()

    // English again: the names are the server's, the choice made is kept
    await pick(page, 'English', 'English')
    await expect(row(page, 'tn')).toContainText('Translation Notes')
    await expect(box(page, 'tn')).toBeChecked()
    await expect(page.getByText('Translation Notes (vi)')).toBeVisible()
  })
})

// The findings note (docs/L10N.md, "Findings note"): after a document is generated, the result page of DOC (`frontend/src/routes/settings`) fetches `<key>.findings.json` from the
// file server and shows a quiet "N notes about this document" next to the download link, opening into the findings in plain words in the page language, in two groups, with the
// finding's own English text under "Technical detail". A document with no findings, no file or a file that cannot be read shows nothing at all and no error.
//
// The wizard's data calls, the generation (`POST /documents_docx`, `GET /task_status/…`, which the page polls every five seconds) and the findings file are stubbed, so the test does
// not depend on the data of the day, on the approval switch of the stack or on a real job; the Chinese messages are a fixture of the ids the page asks for. What the real backend writes in
// the file is checked by the Rust job tests (`doc-jobs`) and the real drafts by the catalog tests; the stub entries are in the shapes the pipeline writes (`message`; the core's `detail`).
test.describe('the findings note on the result page', () => {
  const KEY = 'findings_fixture_key'
  const ZH: Record<string, string> = {
    common_language_name: '简体中文',
    common_language_english_name: 'Chinese (Simplified)',
    common_findings_note: '关于此文档的说明：{count}',
    common_findings_group_document: '关于您的文档',
    common_findings_group_source: '关于源资源',
    common_findings_technical: '技术细节',
    common_findings_severity_warning: '警告',
    common_findings_source_origin: '这来自源资源，而不是来自 DOC。DOC 按资源原样打印了文本。',
    common_finding_src_glued_title: '源文本中的节号与第一个词连在一起',
    common_finding_no_verse_text_title: '此语言没有圣经文本',
    common_finding_repo_unavailable_title: '源资源库不可用'
  }
  const FINDINGS = [
    { code: 'no_verse_text_notice', severity: 'info', lang: 'gu', message: 'No Bible text is available for gu in the source catalog; the document says so in a note near its top' },
    { code: 'usfm_not_found', severity: 'warning', lang: 'fr', book: 'jud', repo: 'https://git.door43.org/x/fr_ulb', message: 'https://git.door43.org/x/fr_ulb has no USFM file for jud; the book is empty in the document' },
    { code: 'english_book_name_in_source', severity: 'info', lang: 'es-419', resource: 'tn', book: 'rom', count: 4, samples: ['Rom 12:18'], message: '4 reference(s) in the tn source text of es-419 are written with an English book name', detail: '4 reference(s) in the tn source text of es-419 are written with an English book name (e.g. Rom 12:18)' },
    { code: 'repo_unavailable', severity: 'error', repo: 'fr_tn', detail: 'timeout after 3 attempt(s): git clone fr_tn' },
    { code: 'chapter_beyond_table', severity: 'warning', book: 'rev', chapter: 23, detail: 'static table says 22' }
  ]
  const TYPES = [['tn', 'Translation Notes']]

  const errors = (page: Page) => {
    const seen: string[] = []
    page.on('pageerror', (e) => seen.push(String(e)))
    return seen
  }

  /** Through the wizard to the review page with everything stubbed, generate, and wait until the page says it is complete. `findings` answers the findings file. */
  async function generate(page: Page, findings: Parameters<Page['route']>[1], chinese = false, docType: 'docx' | 'pdf' = 'docx') {
    await page.route('**/l10n/web/languages', (route) =>
      route.fulfill({ json: { approval: 'draft', languages: [{ code: 'en', name: 'English', english_name: 'English' }, { code: 'zh', name: '简体中文', english_name: 'Chinese (Simplified)' }] } })
    )
    await page.route('**/l10n/web/catalog/zh**', (route) => route.fulfill({ json: { requested: 'zh', language: 'zh', approval: 'draft', version: 'fixture', messages: ZH } }))
    await page.route('**/resource_types/vi/**', (route) => route.fulfill({ json: TYPES }))
    await page.route(/\/documents(_docx)?$/, (route) => route.fulfill({ json: { task_id: 'findings-task' } }))
    await page.route('**/task_status/findings-task', (route) => route.fulfill({ json: { state: 'SUCCESS', result: KEY } }))
    await page.route(`**/${KEY}.findings.json`, findings)
    await page.goto(DOC_LANGUAGES)
    await expect(page.getByText('Tiếng Việt (Vietnamese)')).toBeVisible({ timeout: 90_000 })
    await page.getByText('Tiếng Việt (Vietnamese)').click()
    await page.locator('button.next-button:visible').click()
    await expect(page.getByPlaceholder('Search NT books')).toBeVisible({ timeout: 90_000 })
    await page.locator('input[type=checkbox]').first().check({ timeout: 90_000 })
    await page.locator('button.next-button:visible').click()
    await page.waitForURL('**/resource_types', { timeout: 90_000 })
    await page.locator('label[for^=lang0-resourcetype-]', { has: page.getByText('tn', { exact: true }) }).locator('input[type=checkbox]').check()
    await page.locator('button.next-button:visible').click()
    await page.waitForURL('**/settings', { timeout: 90_000 })
    if (chinese) await pick(page, 'chinese', /简体中文/)
    if (docType === 'pdf') {
      // a stack that has the PDF choice turned off (PUBLIC_TURN_OFF_PDF) has no PDF radio: there is nothing to test there
      test.skip((await page.locator('input[name=docType][value=pdf]').count()) === 0, 'the PDF choice is turned off on this stack')
      await page.locator('input[name=docType][value=pdf]').check()
    }
    await page.getByRole('button', { name: 'Generate File' }).click()
    await expect(page.getByText('Complete!')).toBeVisible({ timeout: 60_000 }) // the page polls every five seconds
  }

  const note = (page: Page) => page.getByTestId('doc-findings')

  test('a document with findings shows a count next to the download link; the details are grouped, ordered by severity, and keep the English detail', async ({ page }) => {
    test.setTimeout(240_000)
    const seen = errors(page)
    await generate(page, (route) => route.fulfill({ json: FINDINGS }))
    // the quiet note: the count of all findings, next to the download link, and nothing of the details yet
    await expect(note(page)).toBeVisible()
    await expect(note(page).locator('summary').first()).toHaveText('5 notes about this document')
    await expect(page.getByText('About your document')).toBeHidden()
    await expect(page.getByText('Verses not found')).toBeHidden()
    await expect(note(page).locator('xpath=preceding-sibling::a[1]')).toContainText('Download') // right after the download link
    // the worst severity decides the note's look
    await expect(note(page)).toHaveAttribute('data-worst', 'error')

    await note(page).locator('summary').first().click()
    const document = note(page).locator('section[data-group=document]')
    await expect(document.getByRole('heading', { name: 'About your document' })).toBeVisible()
    // the requester's findings, the warning before the two info lines
    await expect(document.locator('li')).toHaveCount(3)
    await expect(document.locator('li').nth(0)).toHaveAttribute('data-code', 'usfm_not_found')
    await expect(document.locator('li').nth(0)).toContainText('Verses not found')
    await expect(document.locator('li').nth(0)).toContainText('has no scripture file for this book')
    await expect(document.locator('li').nth(1)).toHaveAttribute('data-severity', 'info')
    await expect(document.locator('li').nth(1)).toContainText('No Bible text for this language')
    await expect(document.locator('li').nth(2)).toContainText('English book names in the source text')
    // the technical reader's text stays: closed until asked for, then the backend's own English with the book, the chapter, the counts and the samples
    const technical = document.locator('li').nth(2).locator('details')
    await expect(technical.getByText('4 reference(s) in the tn source text')).toBeHidden()
    await technical.locator('summary').click()
    await expect(technical.getByText('Rom 12:18')).toBeVisible()
    await expect(technical.getByText('english_book_name_in_source')).toBeVisible()

    // the maintainers' findings are collapsed behind their own disclosure, the error first
    const source = note(page).locator('details[data-group=source]')
    const sourceSummary = source.locator(':scope > summary')
    await expect(sourceSummary).toHaveText('About the source resources (2)')
    await expect(source.getByText('Source repository unavailable')).toBeHidden()
    await sourceSummary.click()
    await expect(source.locator('li')).toHaveCount(2)
    await expect(source.locator('li').nth(0)).toHaveAttribute('data-severity', 'error')
    await expect(source.locator('li').nth(0)).toContainText('Source repository unavailable')
    await expect(source.locator('li').nth(0)).toContainText('Problem')
    await expect(source.locator('li').nth(1)).toContainText('Chapter beyond the usual range')
    await expect(source.locator('li').nth(1)).toContainText('rev · 23')
    expect(seen).toEqual([])
  })

  test('only info findings make the quietest note; a code the page does not know is shown under the generic title with its own text', async ({ page }) => {
    test.setTimeout(240_000)
    await generate(page, (route) => route.fulfill({ json: [FINDINGS[0], { code: 'a_code_from_the_future', severity: 'warning', message: 'something DOC has not told the page about' }] }))
    await expect(note(page).locator('summary').first()).toHaveText('2 notes about this document')
    await expect(note(page)).toHaveAttribute('data-worst', 'warning')
    await note(page).locator('summary').first().click()
    const unknown = note(page).locator('li[data-code=a_code_from_the_future]')
    await expect(unknown).toContainText('Other note')
    await unknown.locator('summary').click()
    await expect(unknown).toContainText('something DOC has not told the page about')
    await expect(note(page).locator('details[data-group=source]')).toHaveCount(0) // no maintainer finding: no second group
  })

  test('the note, the groups and the titles are in the language of the page (Chinese), the English detail stays English', async ({ page }) => {
    test.setTimeout(240_000)
    await generate(page, (route) => route.fulfill({ json: FINDINGS }), true)
    await expect(note(page).locator('summary').first()).toHaveText('关于此文档的说明：5')
    await note(page).locator('summary').first().click()
    await expect(note(page).getByRole('heading', { name: '关于您的文档' })).toBeVisible()
    await expect(note(page).locator('li[data-code=no_verse_text_notice]')).toContainText('此语言没有圣经文本')
    await expect(note(page).locator('li[data-code=usfm_not_found]')).toContainText('警告')
    await expect(note(page).locator('details[data-group=source] > summary')).toHaveText('关于源资源 (2)')
    // a message the fixture has no Chinese for is the English one, per message
    await expect(note(page).locator('li[data-code=usfm_not_found]')).toContainText('Verses not found')
    const technical = note(page).locator('li[data-code=no_verse_text_notice] details')
    await expect(technical.locator('summary')).toHaveText('技术细节')
    await technical.locator('summary').click()
    await expect(technical.locator('p')).toHaveAttribute('lang', 'en')
    await expect(technical.locator('p')).toContainText('No Bible text is available for gu in the source catalog')
  })

  test('a document with only info findings has no note: the details are behind a quiet link, and open the same way', async ({ page }) => {
    test.setTimeout(240_000)
    const seen = errors(page)
    await generate(page, (route) => route.fulfill({ json: INFO_ONLY }))
    await expect(note(page)).toHaveAttribute('data-note', 'false')
    await expect(note(page).locator('summary').first()).toHaveText('Details about this document')
    await expect(page.getByText('notes about this document')).toHaveCount(0)
    await expect(page.getByText('note about this document')).toHaveCount(0)
    await note(page).locator('summary').first().click()
    await expect(note(page).locator('li')).toHaveCount(2)
    await expect(note(page).locator('li').first()).toContainText('Note') // the severity word of an info finding
    await expect(note(page).locator('li[data-code=cross_chapter_middle_included]')).toContainText('The chapters between the two ends are shown in full')
    expect(seen).toEqual([])
  })

  test('source findings: the note shows for the warnings, source problems are never a red Problem, the places are compact, and the neutral sentences say it is the source\'s, not DOC\'s', async ({ page }) => {
    test.setTimeout(240_000)
    const seen = errors(page)
    await generate(page, (route) => route.fulfill({ json: SOURCE_FINDINGS }))
    await expect(note(page).locator('summary').first()).toHaveText('3 notes about this document')
    // the checker called one of them an error (`source_severity`); the page shows the capped severity: a warning, not red
    await expect(note(page)).toHaveAttribute('data-worst', 'warning')
    await expect(note(page)).toHaveAttribute('data-note', 'true')
    await note(page).locator('summary').first().click()
    // no finding is about the requester's document: the one group there is, the source group, is visible and open, not behind a switch
    await expect(note(page).locator('section[data-group=document]')).toHaveCount(0)
    const source = note(page).locator('details[data-group=source]')
    await expect(source).toHaveAttribute('open', '')
    await expect(source.locator(':scope > summary')).toHaveText('About the source resources (3)')
    await expect(source.locator('li')).toHaveCount(3)
    for (const li of await source.locator('li').all()) {
      await expect(li).toHaveAttribute('data-severity', 'warning')
      await expect(li).not.toContainText('Problem')
    }
    // the located items: book, places (up to three), and how many in the book
    const glued = source.locator('li[data-code=verse-number-glued]')
    await expect(glued).toContainText('A verse number is joined to the first word in the source')
    await expect(glued.getByTestId('finding-places')).toContainText('JUD 1:5 · 1:9 · 2:3-4')
    await expect(glued.getByTestId('finding-places')).toContainText('In this book: 12')
    await expect(source.locator('li[data-code=unclosed-note]').getByTestId('finding-places')).toHaveText('JUD 1:7')
    await expect(source.locator('li[data-code=unclosed-note]').getByTestId('finding-places')).not.toContainText('In this book')
    await expect(source.locator('li[data-code=chapter-gap]').getByTestId('finding-places')).toHaveText('JUD 3')
    // neutral wording, no tool named, and the pointer (the deployment setting's default is `neutral`)
    await expect(page.getByTestId('doc-findings-source-origin')).toHaveText('This comes from the source resource, not from DOC. DOC printed the text as the resource has it.')
    await expect(page.getByTestId('doc-findings-source-fix-hint')).toContainText('Source text problems like this are normally corrected in the source resource itself, by the team that maintains it.')
    // the source group opens with the two neutral sentences and nothing before them
    await expect(source.locator('p.findings-hint')).toHaveCount(2)
    await expect(source.locator('summary + p.findings-hint')).toHaveAttribute('data-testid', 'doc-findings-source-origin')
    // the unclosed note says what the document does: the text after it is printed in the note
    await expect(source.locator('li[data-code=unclosed-note]')).toContainText('the text after it is printed in the note, not in the verse')
    await expect(note(page)).not.toContainText(/kitchen|onion|sefer/i)
    // the technical detail stays English and left to right, with the code and the place
    const technical = source.locator('li[data-code=unclosed-note] details')
    await technical.locator('summary').click()
    await expect(technical.locator('p')).toHaveAttribute('lang', 'en')
    await expect(technical.locator('p')).toHaveAttribute('dir', 'ltr')
    await expect(technical.locator('p')).toContainText('unclosed-note · JUD 1:7 · a footnote is opened and never closed')
    expect(seen).toEqual([])
  })

  test('source findings in Chinese: the title and the sentence come in the page language, the places and the technical detail stay Latin and English', async ({ page }) => {
    test.setTimeout(240_000)
    await generate(page, (route) => route.fulfill({ json: SOURCE_FINDINGS }), true)
    await note(page).locator('summary').first().click()
    const glued = note(page).locator('li[data-code=verse-number-glued]')
    await expect(glued).toContainText('源文本中的节号与第一个词连在一起')
    await expect(glued).toContainText('警告')
    await expect(page.getByTestId('doc-findings-source-origin')).toContainText('这来自源资源')
    await expect(glued.getByTestId('finding-places').locator('bdi')).toHaveAttribute('dir', 'ltr')
    await expect(glued.getByTestId('finding-places')).toContainText('JUD 1:5 · 1:9 · 2:3-4')
  })

  test('with PDF chosen the note sits under the PDF link and the HTML view is offered on the same result: one note, never two', async ({ page }) => {
    test.setTimeout(240_000)
    await generate(page, (route) => route.fulfill({ json: SOURCE_FINDINGS }), false, 'pdf')
    await expect(note(page)).toHaveCount(1)
    await expect(note(page).locator('xpath=preceding-sibling::a[1]')).toContainText('Download')
    await expect(page.getByText('View HTML Online')).toBeVisible()
  })

  test('a document with no findings shows nothing at all', async ({ page }) => {
    test.setTimeout(240_000)
    const seen = errors(page)
    await generate(page, (route) => route.fulfill({ json: [] }))
    await expect(page.getByText('Complete!')).toBeVisible()
    await expect(page.getByText('Download').first()).toBeVisible()
    await expect(note(page)).toHaveCount(0)
    await expect(page.locator('main, body').first()).not.toContainText('notes about this document')
    expect(seen).toEqual([])
  })

  for (const [name, answer] of [
    ['no file (404, as the Python stack answers)', (route: Parameters<Parameters<Page['route']>[1]>[0]) => route.fulfill({ status: 404, body: 'Not Found' })],
    ['a server error', (route: Parameters<Parameters<Page['route']>[1]>[0]) => route.fulfill({ status: 500, body: 'oops' })],
    ['a body that is not JSON', (route: Parameters<Parameters<Page['route']>[1]>[0]) => route.fulfill({ status: 200, contentType: 'application/json', body: '[{"code": "usfm_not_found", ' })],
    ['an HTML page where the file should be', (route: Parameters<Parameters<Page['route']>[1]>[0]) => route.fulfill({ status: 200, contentType: 'text/html', body: '<html><body>index</body></html>' })],
    ['JSON that is not a list', (route: Parameters<Parameters<Page['route']>[1]>[0]) => route.fulfill({ json: { error: 'nope' } })],
    ['a failed request', (route: Parameters<Parameters<Page['route']>[1]>[0]) => route.abort('failed')]
  ] as const) {
    test(`${name}: the page is as it was, with no note and no error`, async ({ page }) => {
      test.setTimeout(240_000)
      const seen = errors(page)
      await generate(page, answer)
      await expect(page.getByText('Complete!')).toBeVisible()
      await expect(page.getByText('Download').first()).toBeVisible()
      await expect(note(page)).toHaveCount(0)
      await expect(page.getByText('notes about this document')).toHaveCount(0)
      await expect(page.getByText('We\'re sorry')).toHaveCount(0) // the page's error text
      expect(seen).toEqual([])
    })
  }
})
