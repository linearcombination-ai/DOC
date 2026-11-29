import { expect, test } from '@playwright/test'

// The choose-books page: the "New Testament" tab button must hold its label at every width. At sm and wider the two tab buttons show (below that
// the filter menu is used instead). Screenshots of the page at three widths are written to the results folder for a look at them.
const widths = [375, 640, 1280]

for (const width of widths) {
  test(`books page, New Testament tab fits at ${width}px`, async ({ page }, testInfo) => {
    await page.setViewportSize({ width, height: 900 })
    await page.goto('http://localhost:8001/languages')
    await page.getByText('English').first().click()
    await page.getByRole('button', { name: 'Next' }).click()
    await page.getByText('Mateo').or(page.getByText('Matthew')).first().waitFor({ timeout: 120000 })
    await page.screenshot({ path: testInfo.outputPath(`books-${width}.png`), fullPage: true })
    await testInfo.attach(`books-${width}`, { path: testInfo.outputPath(`books-${width}.png`), contentType: 'image/png' })

    // the page itself never scrolls sideways
    const overflow = await page.evaluate(() => document.documentElement.scrollWidth - window.innerWidth)
    expect(overflow).toBeLessThanOrEqual(0)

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
