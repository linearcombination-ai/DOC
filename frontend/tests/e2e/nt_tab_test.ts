import { expect, test } from '@playwright/test'

// The choose-books page: the "New Testament" tab button must hold its label at every width. At sm and wider the two tab buttons show (below that
// the filter menu is used instead). Screenshots of the page at three widths are written to the results folder for a look at them.
const widths = [375, 640, 1280]

// whatever happened, the last state of the page is kept as a picture
test.afterEach(async ({ page }, testInfo) => {
  await page.screenshot({ path: testInfo.outputPath('last-state.png'), fullPage: true }).catch(() => undefined)
})

for (const width of widths) {
  test(`books page, New Testament tab fits at ${width}px`, async ({ page }, testInfo) => {
    await page.setViewportSize({ width: 1280, height: 900 }) // the wizard is walked at a desktop width; the page is then resized
    // the path DOC's own test `use prince with lots of books` takes to a books page that has both testaments (Tok Pisin and Ontenu)
    await page.goto('http://localhost:8001/')
    await page.getByPlaceholder('Search Gateway Languages').fill('tpi')
    await page.getByText('Tok Pisin').click()
    await page.getByRole('button', { name: 'Heart' }).click()
    await page.getByPlaceholder('Search Heart Languages').fill('ont')
    await page.getByText('Ontenu').click()
    await expect(page.getByRole('button', { name: 'Next' })).toBeEnabled({ timeout: 15_000 })
    await page.getByRole('button', { name: 'Next' }).click()
    await expect(page.getByText('Select all')).toBeVisible({ timeout: 120_000 })
    await page.setViewportSize({ width, height: 900 })
    await page.screenshot({ path: testInfo.outputPath(`books-${width}.png`), fullPage: true })
    await testInfo.attach(`books-${width}`, { path: testInfo.outputPath(`books-${width}.png`), contentType: 'image/png' })

    // recorded, not asserted: the wizard's step bar is a little wider than a 640 px window (it is not the tab); the tab buttons are what is asserted below
    const overflow = await page.evaluate(() => document.documentElement.scrollWidth - window.innerWidth)
    testInfo.annotations.push({ type: 'page-overflow-px', description: String(overflow) })
    console.log(`page overflow at ${width}px: ${overflow}px`)

    if (width >= 640) {
      for (const name of ['Old Testament', 'New Testament']) {
        const tab = page.getByRole('button', { name, exact: true })
        await expect(tab).toBeVisible()
        const m = await tab.evaluate((el) => ({
          scrollW: el.scrollWidth,
          clientW: el.clientWidth,
          scrollH: el.scrollHeight,
          clientH: el.clientHeight,
          right: el.getBoundingClientRect().right,
          left: el.getBoundingClientRect().left,
          innerW: window.innerWidth,
          lineHeight: parseFloat(getComputedStyle(el).lineHeight) || 0
        }))
        // the label is not clipped (nothing wider or taller than the box) and it is on one line
        expect(m.scrollW, `${name}: label wider than its button`).toBeLessThanOrEqual(m.clientW)
        expect(m.scrollH, `${name}: label taller than its button`).toBeLessThanOrEqual(m.clientH)
        expect(m.clientH, `${name}: label wrapped onto two lines`).toBeLessThan(m.lineHeight * 2 + 8)
        expect(m.left).toBeGreaterThanOrEqual(0)
        expect(m.right).toBeLessThanOrEqual(m.innerW)
      }
      await page.getByRole('button', { name: 'New Testament', exact: true }).click()
      await expect(page.getByPlaceholder('Search NT books')).toBeVisible()
      await page.screenshot({ path: testInfo.outputPath(`books-nt-${width}.png`), fullPage: true })
      await testInfo.attach(`books-nt-${width}`, { path: testInfo.outputPath(`books-nt-${width}.png`), contentType: 'image/png' })
    }
  })
}
