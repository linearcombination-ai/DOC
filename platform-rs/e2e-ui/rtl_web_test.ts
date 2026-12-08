// Right to left on the web pages (plan: data/doc-rs-rtl-zh-plan, section A.4; platform-rs/docs/L10N.md, "Direction"), through the real stack and **no Arabic-script language file**:
// the page asks the API for `GET /l10n/web/languages` and `GET /l10n/web/catalog/arb`, and here both answers are made up by the test (`stubRtl`): a list of English and Arabic, and a
// catalog of a handful of Arabic strings (a test fixture, not a draft: it is nowhere in the catalog directories, so it cannot be served by any stack). The pages then run exactly
// as they will for a real right-to-left language, in a real browser, at 360, 640 and 1200 px.
//
// What is proved, for the STET, Passages and DOC pages:
//   * `<html lang dir>` and the computed `direction` of the body say right to left, nothing scrolls sideways;
//   * mirror symmetry: the same elements, measured in English and in the stubbed language on the same page, sit at the mirrored place (the anchored edge, within 2 px);
//   * the Gateway and Heart tabs change order and have their rounded corners on the outside; the Back and Next arrows are mirrored (they point the other way);
//   * the picker: `dir=auto` on the field, `dir` per option, the list opens at the end edge of the field;
//   * the STET switch: the thumb starts at the other end of the track, moves to the other end, and stays inside the track in both states;
//   * the modal's close button is at the mirrored place; Latin words and numbers in an Arabic sentence (the isolates of decision G8) show in the right order of the text;
//   * English comes back (a left-to-right page after a right-to-left one is what it was: `dir=ltr`, the mirror undone).
// Screenshots of each page in each width go to RTL_SHOTS_DIR (the CI job uploads them as an artifact for the captain's test round).
//
// RTL_STUB_BACKEND=1 (not set in CI) also answers the pages' own data calls with a few made-up languages, so the test can run against `vite dev` alone, without the stack.
import { expect, test } from '@playwright/test'
import type { Locator, Page } from '@playwright/test'

const UI = process.env.UI_BASE ?? 'http://localhost:8001'
const SHOTS = process.env.RTL_SHOTS_DIR ?? ''
const EXPECTED = process.env.EXPECT_APPROVAL ?? 'draft'

const FSI = '\u2068'
const PDI = '\u2069'
/** The Arabic words of the stub catalog. A fixture for the layout, written by hand for this test; the real Arabic drafts do not exist yet. */
const ARABIC: Record<string, string> = {
  common_back: 'رجوع',
  common_next: 'التالي',
  common_close: 'إغلاق',
  common_gateway: 'اللغات الأساسية',
  common_heart: 'لغات القلب',
  common_interface_language: 'لغة الواجهة',
  common_language_name: 'العربية',
  common_language_english_name: 'Arabic (Standard)',
  common_your_selections_heading: 'اختياراتك',
  common_search_gateway_languages: 'ابحث عن اللغات الأساسية',
  common_search_heart_languages: 'ابحث عن لغات القلب',
  common_search_by_name_or_code: 'ابحث بالاسم أو الرمز',
  common_step_of: `الخطوة ${FSI}{current}${PDI} من ${FSI}{total}${PDI}`,
  stet_select_source_language: 'اختر اللغة المصدر',
  stet_source_language: 'اللغة المصدر',
  stet_increase_line_spacing: 'زيادة المسافة بين الأسطر',
  passages_select_languages: 'اختر لغتين على الأكثر',
  passages_language: 'اللغة',
  doc_select_languages: 'اختر لغتين على الأكثر',
  doc_step_languages: 'اللغات'
}
const ARB = { code: 'arb', name: 'العربية', english_name: 'Arabic (Standard)' }

/** The pages that carry the tabs, the breadcrumb and the picker. */
const PAGES = [
  { name: 'STET source languages', url: `${UI}/stet/source_languages`, slug: 'stet' },
  { name: 'Passages languages', url: `${UI}/passages/language`, slug: 'passages' },
  { name: "DOC's languages", url: `${UI}/languages`, slug: 'doc' }
] as const

/** Make the API offer English and Arabic and serve the fixture for `arb` (and nothing for any other language), whatever the approval switch of the stack. */
async function stubRtl(page: Page) {
  await page.route('**/l10n/web/languages', (route) =>
    route.fulfill({ json: { approval: 'draft', languages: [{ code: 'en', name: 'English', english_name: 'English' }, ARB] } })
  )
  await page.route('**/l10n/web/catalog/arb**', (route) =>
    route.fulfill({ json: { requested: 'arb', language: 'arb', approval: 'draft', version: 'rtl-fixture', messages: ARABIC } })
  )
  if (process.env.RTL_STUB_BACKEND) {
    const rows = [
      ['am', 'Amharic', true],
      ['fr', 'French', true],
      ['sw', 'Swahili', true],
      ['abc', 'Abc heart', false],
      ['xyz', 'Xyz heart', false]
    ]
    await page.route(/:5005\/(stet\/(source|target)_languages|language_codes_and_names)/, (route) =>
      route.fulfill({ json: rows.map(([c, n, g]) => [c, n, g]) })
    )
  }
}

/** Two boxes are the same place: within 2 px (a border or a rounding). */
const near = (actual: number, expected: number, message: string) => expect(Math.abs(actual - expected), `${message}: ${actual} against ${expected}`).toBeLessThanOrEqual(2)

const combobox = (page: Page) => page.locator('input[role=combobox]')

async function openPage(page: Page, url: string) {
  await stubRtl(page)
  await page.goto(url)
  await expect(combobox(page)).toBeVisible()
  await expect(page.locator('html')).toHaveAttribute('lang', 'en')
}

async function choose(page: Page, query: string, name: string, expectDir: 'ltr' | 'rtl') {
  const box = combobox(page)
  await box.click()
  await box.fill(query)
  await page.getByRole('option', { name }).click()
  await expect(page.locator('html')).toHaveAttribute('dir', expectDir)
}

type Box = { left: number; right: number; width: number; top: number; height: number }
async function box(locator: Locator): Promise<Box | null> {
  if ((await locator.count()) === 0 || !(await locator.first().isVisible())) return null
  const b = await locator.first().boundingBox()
  return b && { left: b.x, right: b.x + b.width, width: b.width, top: b.y, height: b.height }
}

/** What the page says about itself: direction, overflow, the first rows of the tab group and the arrows. */
const facts = (page: Page) =>
  page.evaluate(() => {
    const px = (v: string) => parseFloat(v) || 0
    const tabs = [...document.querySelectorAll<HTMLElement>('.tab-btn')].filter((b) => b.offsetParent !== null)
    return {
      dir: document.documentElement.dir,
      lang: document.documentElement.lang,
      bodyDirection: getComputedStyle(document.body).direction,
      overflow: document.documentElement.scrollWidth - window.innerWidth,
      tabs: tabs.map((b) => {
        const s = getComputedStyle(b)
        return {
          x: b.getBoundingClientRect().x,
          tl: px(s.borderTopLeftRadius),
          tr: px(s.borderTopRightRadius),
          bl: px(s.borderBottomLeftRadius),
          br: px(s.borderBottomRightRadius),
          bw: [px(s.borderLeftWidth), px(s.borderRightWidth)]
        }
      }),
      arrows: [...document.querySelectorAll<SVGElement>('button svg')]
        .filter((s) => s.getBoundingClientRect().width > 0 && s.closest('button')?.className.match(/border|next-button/))
        .map((s) => ({ transform: getComputedStyle(s).transform, next: !!s.closest('.next-button') }))
    }
  })

async function shot(page: Page, slug: string, state: string, width: number) {
  if (SHOTS) await page.screenshot({ path: `${SHOTS}/${slug}-${state}-${width}.png`, fullPage: true })
}

test.describe('right to left: a stubbed Arabic language on the real pages', () => {
  test.skip(EXPECTED !== 'draft' && !process.env.RTL_STUB_BACKEND, 'the stub makes it independent of the switch, but the pages are the draft job\'s')

  for (const width of [360, 640, 1200]) {
    for (const p of PAGES) {
      test.describe(`${p.name}, ${width} px wide`, () => {
        test.use({ viewport: { width, height: 800 }, locale: 'en-US' })

        test('the page mirrors: dir, no sideways scroll, the same elements at the mirrored place, the tabs, the arrows, the picker, and English comes back', async ({ page }) => {
          await openPage(page, p.url)
          // the tabs are drawn when the page has hydrated: from 640 px there are two, below that the filter menu button stands in for them
          if (width >= 640) await expect(page.locator('.tab-btn:visible')).toHaveCount(2)
          else await expect(page.locator('div.sm\\:hidden.flex > button').first()).toBeVisible()
          const ltr = await facts(page)
          expect(ltr.dir).toBe('ltr')
          expect(ltr.overflow).toBeLessThanOrEqual(0)
          const probes = {
            picker: combobox(page),
            tab1: page.locator('.tab-btn:visible').nth(0),
            tab2: page.locator('.tab-btn:visible').nth(1),
            backButton: page.locator('button:has(svg)').filter({ hasText: /^\s*Back\s*$/ }),
            disabledArrow: page.locator('button:disabled:has(svg)').first()
          }
          const before: Record<string, Box | null> = {}
          for (const [k, l] of Object.entries(probes)) before[k] = await box(l)
          await shot(page, p.slug, 'ltr', width)

          await choose(page, 'arb', 'العربية', 'rtl')
          await expect(page.locator('html')).toHaveAttribute('lang', 'arb')
          await expect(page.getByRole('combobox', { name: 'لغة الواجهة' })).toBeVisible()
          const rtl = await facts(page)
          expect(rtl.dir).toBe('rtl')
          expect(rtl.bodyDirection).toBe('rtl')
          expect(rtl.overflow, 'nothing scrolls sideways').toBeLessThanOrEqual(0)
          await shot(page, p.slug, 'rtl', width)

          // the anchored edges are mirrored: Back and the first tab at the start, the picker at the end
          const after: Record<string, Box | null> = {}
          for (const [k, l] of Object.entries(probes)) after[k] = await box(l)
          const mirrorStart = (k: string) => {
            if (!before[k] || !after[k]) return
            near(after[k]!.right, width - before[k]!.left, `${k}: its start edge is the right edge now`)
          }
          const mirrorEnd = (k: string) => {
            if (!before[k] || !after[k]) return
            near(after[k]!.left, width - before[k]!.right, `${k}: its end edge is the left edge now`)
          }
          mirrorEnd('picker')
          mirrorStart('backButton')
          mirrorStart('disabledArrow')

          // tabs (a tablet or wider): the order flips, the rounded corners stay on the outside, the divider on the inside
          if (ltr.tabs.length === 2) {
            expect(rtl.tabs.length).toBe(2)
            expect(ltr.tabs[0]!.x, 'English: the first tab is on the left').toBeLessThan(ltr.tabs[1]!.x)
            expect(rtl.tabs[0]!.x, 'right to left: the first tab is on the right').toBeGreaterThan(rtl.tabs[1]!.x)
            const [a, b] = ltr.tabs as [(typeof ltr.tabs)[0], (typeof ltr.tabs)[0]]
            expect([a.tl > 0, a.tr, a.bl > 0, a.br]).toEqual([true, 0, true, 0]) // English: the first tab is rounded on the left only
            expect([b.tl, b.tr > 0, b.bl, b.br > 0]).toEqual([0, true, 0, true])
            const [c, d] = rtl.tabs as [(typeof rtl.tabs)[0], (typeof rtl.tabs)[0]]
            expect([c.tl, c.tr > 0, c.bl, c.br > 0], 'the first tab is rounded on the right now').toEqual([0, true, 0, true])
            expect([d.tl > 0, d.tr, d.bl > 0, d.br], 'the second tab is rounded on the left now').toEqual([true, 0, true, 0])
          }

          // the arrows point the other way (Back and Next are drawn once, mirrored by a class)
          expect(ltr.arrows.length).toBeGreaterThan(0)
          for (const a of ltr.arrows) expect(a.transform, 'English: no mirror').toBe('none')
          for (const a of rtl.arrows) expect(a.transform, 'right to left: mirrored').toBe('matrix(-1, 0, 0, 1, 0, 0)')

          // the picker: the field takes the direction of what is in it, an Arabic option is right to left and an English one left to right, the list opens at the end edge
          await expect(combobox(page)).toHaveAttribute('dir', 'auto')
          const field = combobox(page)
          await field.click()
          const list = page.getByRole('listbox')
          await expect(list).toBeVisible()
          await expect(page.getByRole('option', { name: 'العربية' })).toHaveAttribute('dir', 'rtl')
          await expect(page.getByRole('option', { name: 'English' })).toHaveAttribute('dir', 'ltr')
          const fb = (await box(field))!
          const lb = (await box(list))!
          near(lb.left, fb.left, 'the list is anchored at the left (end) edge of the field')
          expect(lb.left).toBeGreaterThanOrEqual(0)
          expect(lb.right).toBeLessThanOrEqual(width)
          await page.keyboard.press('Escape')

          // English again: nothing is left of the mirror
          await choose(page, 'en', 'English', 'ltr')
          const back = await facts(page)
          expect(back.dir).toBe('ltr')
          expect(back.tabs.map((t) => [t.tl > 0, t.tr > 0, t.bl > 0, t.br > 0])).toEqual(ltr.tabs.map((t) => [t.tl > 0, t.tr > 0, t.bl > 0, t.br > 0]))
          for (const a of back.arrows) expect(a.transform).toBe('none')
          const again = await box(probes.picker)
          near(again!.right, before.picker!.right, 'the picker is back at the right')
        })
      })
    }
  }

  test.describe('the STET switch', () => {
    for (const width of [360, 1200]) {
      test(`the thumb starts at the other end of the track, moves to the other end and stays inside it, ${width} px wide`, async ({ page }) => {
        await page.setViewportSize({ width, height: 800 })
        // the settings page is reached the way a reader reaches it, by a client-side step of the app (a direct load of that page is not what the app is built for)
        await openPage(page, `${UI}/stet/source_languages`)
        await page.evaluate(() => {
          const a = document.createElement('a')
          a.id = 'to-settings'
          a.href = '/stet/settings'
          a.textContent = 'settings'
          a.style.cssText = 'position:fixed;top:0;left:0;z-index:9999;background:white'
          document.body.append(a)
        })
        await page.locator('#to-settings').click()
        await expect(page).toHaveURL(/\/stet\/settings$/)
        const track = page.locator('.switch .track').first()
        const thumb = page.locator('.switch .thumb').first()
        await expect(track).toBeVisible()
        const input = page.locator('#use-increased-line-spacing')
        const toggle = page.locator('label[for=use-increased-line-spacing]')
        // `fromStart` is how far left of the middle of the track the middle of the thumb is: positive, the thumb is at the left end
        const state = async () => {
          await page.waitForTimeout(450) // the thumb slides for 300 ms
          const [t, h] = [(await box(track))!, (await box(thumb))!]
          expect(h.left, 'the thumb is inside the track').toBeGreaterThanOrEqual(t.left - 0.5)
          expect(h.right, 'the thumb is inside the track').toBeLessThanOrEqual(t.right + 0.5)
          return { t, h, checked: await input.isChecked(), fromStart: (t.left + t.right) / 2 - (h.left + h.right) / 2 }
        }
        // off: the thumb is at the start end; on: at the other end (left to right: off is left, on is right; right to left: the reverse)
        const side = (s: { checked: boolean; fromStart: number }, dir: 'ltr' | 'rtl') =>
          expect(Math.sign(s.fromStart), `${dir}, ${s.checked ? 'on' : 'off'}`).toBe(s.checked === (dir === 'ltr') ? -1 : 1)
        const first = await state()
        side(first, 'ltr')
        await toggle.click()
        const second = await state()
        expect(second.checked).toBe(!first.checked)
        side(second, 'ltr')
        const travel = Math.abs(second.h.left - first.h.left)
        expect(travel, 'the thumb moves').toBeGreaterThan(10)

        await choose(page, 'arb', 'العربية', 'rtl')
        const third = await state() // same checked state as `second`
        expect(third.checked).toBe(second.checked)
        side(third, 'rtl')
        await toggle.click()
        const fourth = await state()
        side(fourth, 'rtl')
        near(Math.abs(fourth.h.left - third.h.left), travel, 'the thumb slides as far as it did')
        expect(Math.sign(third.fromStart), 'the thumb is at the other end than in English for the same state').toBe(-Math.sign(second.fromStart))
        await shot(page, 'stet-settings', 'rtl-on', width)
      })
    }
  })

  test.describe('the modal and the basket on a phone', () => {
    test.use({ viewport: { width: 360, height: 800 } })
    for (const p of PAGES) {
      test(`${p.name}: the filter menu's Close button sits at the mirrored place`, async ({ page }) => {
        await openPage(page, p.url)
        const open = page.locator('div.sm\\:hidden.flex > button').first()
        const dialogBox = async () => {
          const close = page.getByRole('button', { name: /^(Close|إغلاق)$/ }).first()
          await expect(close).toBeVisible()
          const dialog = page.locator('dialog[open] > div, dialog[open]').first()
          return { close: (await box(close))!, dialog: (await box(dialog))! }
        }
        await open.click()
        const e = await dialogBox()
        await page.keyboard.press('Escape')
        await choose(page, 'arb', 'العربية', 'rtl')
        await open.click()
        const r = await dialogBox()
        near(r.dialog.right - r.close.right, e.close.left - e.dialog.left, 'the Close button is the same distance from the right edge as it was from the left')
      })
    }
  })

  test('on a phone the step text is an Arabic sentence with two numbers, each inside its isolate, and the page does not scroll sideways', async ({ page }) => {
    await page.setViewportSize({ width: 360, height: 800 })
    await openPage(page, PAGES[0].url)
    await choose(page, 'arb', 'العربية', 'rtl')
    const step = page.getByText(/^الخطوة/)
    await expect(step).toBeVisible()
    const text = (await step.textContent()) ?? ''
    expect(text).toBe(`الخطوة ${FSI}1${PDI} من ${FSI}3${PDI}`)
    // the rendering order: the first number is to the right of the second, and the sentence starts at the right edge
    const range = await step.evaluate((el) => {
      const r = document.createRange()
      const node = el.firstChild as Text
      const at = (i: number) => {
        r.setStart(node, i)
        r.setEnd(node, i + 1)
        return r.getBoundingClientRect().x
      }
      const s = node.data
      return { word: at(0), one: at(s.indexOf('1')), three: at(s.indexOf('3')) }
    })
    expect(range.word, 'the sentence starts with its first word at the right').toBeGreaterThan(range.one)
    expect(range.one, '1 comes before 3 when read from the right').toBeGreaterThan(range.three)
  })
})

// The language lists show `Name (code)`: the code in parentheses at the end of the line (the right in a left-to-right page, the left in a right-to-left one), kept left to right
// in its own isolate, the name cut with an ellipsis before the code is pushed off the screen; and the empty search box says that the list can be searched by name or by code.
// The rows are made up by the test (a long name, an Arabic name and a few short ones), whatever the stack.
const ROWS = [
  ['fr', 'Français', true],
  ['arb', 'العربية', true],
  ['sw', 'Swahili', true],
  ['pt-br', 'Português Brasileiro com um nome de língua muito longo que não cabe numa linha estreita do telefone', true],
  ['xyz', 'Xyz heart', false]
]
async function stubRows(page: Page) {
  await page.route(/:5005\/(stet\/(source|target)_languages|language_codes_and_names)/, (route) => route.fulfill({ json: ROWS.map(([c, n, g]) => [c, n, g]) }))
}

test.describe('the language lists show the code in parentheses, and the search box says it can be searched by code', () => {
  test.skip(EXPECTED !== 'draft' && !process.env.RTL_STUB_BACKEND, "the stubbed Arabic language is the draft job's")
  for (const width of [360, 1200]) {
    for (const p of PAGES) {
      test(`${p.name}, ${width} px wide: Name (code), the code at the end of the line, in English and in an Arabic page`, async ({ page }) => {
        await page.setViewportSize({ width, height: 800 })
        await stubRtl(page)
        await stubRows(page)
        await page.goto(p.url)
        await expect(combobox(page)).toBeVisible()
        for (const dir of ['ltr', 'rtl'] as const) {
          if (dir === 'rtl') await choose(page, 'arb', 'العربية', 'rtl')
          const search = page.getByLabel(dir === 'ltr' ? 'Search Gateway Languages' : 'ابحث عن اللغات الأساسية')
          // the hint is the placeholder, the accessible name of the box is still its own label
          await expect(search).toHaveAttribute('placeholder', dir === 'ltr' ? 'Search by name or code' : 'ابحث بالاسم أو الرمز')
          await expect(page.getByRole('main').locator('label').first()).toBeVisible()
          // the hint is not cut off: the placeholder's text (its own font) is no wider than the box's inside
          const room = await search.evaluate((el) => {
            const input = el as HTMLInputElement
            const cs = getComputedStyle(input)
            const ph = getComputedStyle(input, '::placeholder')
            const ctx = document.createElement('canvas').getContext('2d')!
            ctx.font = ph.font
            const inside = input.clientWidth - parseFloat(cs.paddingLeft) - parseFloat(cs.paddingRight)
            return { text: ctx.measureText(input.placeholder).width, inside }
          })
          expect(room.text, `the hint needs ${room.text} px, the box has ${room.inside}`).toBeLessThanOrEqual(room.inside)
          const row = page.getByRole('main').locator('label').filter({ hasText: '(sw)' })
          await expect(row.locator('bdi')).toHaveText('(sw)')
          await expect(row.locator('bdi')).toHaveAttribute('dir', 'ltr')
          // the option's accessible name has the name and the code: the input is named by its label
          await expect(page.getByRole(p.slug === 'passages' || p.slug === 'doc' ? 'checkbox' : 'radio', { name: 'Swahili (sw)' })).toHaveCount(1)
          const name = row.locator('span[dir=auto]')
          const code = await box(row.locator('bdi'))
          const nm = await box(name)
          if (dir === 'ltr') expect(code!.left, 'English: the code is at the right of the name').toBeGreaterThanOrEqual(nm!.right - 1)
          else expect(code!.right, 'Arabic page: the code is at the left of the name').toBeLessThanOrEqual(nm!.left + 1)
          // the long name is cut before the code, the code stays on the screen, nothing scrolls sideways
          const long = page.getByRole('main').locator('label').filter({ hasText: '(pt-br)' })
          const lc = await box(long.locator('bdi'))
          expect(lc!.left).toBeGreaterThanOrEqual(0)
          expect(lc!.right).toBeLessThanOrEqual(width)
          const cut = await long.locator('span[dir=auto]').evaluate((e) => e.scrollWidth > e.clientWidth)
          if (width === 360) expect(cut, 'at 360 px the long name is cut, not the code').toBe(true)
          expect((await facts(page)).overflow).toBeLessThanOrEqual(0)
          // the search by code still finds the language, and by name too
          await search.fill('pt-br')
          await expect(long).toBeVisible()
          await expect(row).toBeHidden()
          await search.fill('')
          await shot(page, p.slug, `codes-${dir}`, width)
        }
      })
    }
  }
})
