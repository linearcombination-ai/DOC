import { expect, test } from '@playwright/test'

// The Old/New Testament tabs on the choose-books page: the label must fit its button at every width where the tabs are shown
// (from the `sm` breakpoint, 640 px, up; below that the page shows a filter menu instead of the tabs, which has no such label). The widths are the
// narrowest where the tabs show, a tablet and a desktop. A screenshot per width is attached (the CI uploads them).
for (const width of [640, 768, 1280]) {
  test(`new testament tab fits at ${width}px`, async ({ page }, testInfo) => {
    await page.setViewportSize({ width, height: 900 })
    await page.goto('http://localhost:8001/')
    await page.getByText('English').click()
    await page.getByRole('button', { name: 'Next' }).click()
    // the worst case: a wide fallback font (the label overflowed its fixed-width button where the browser's font is wider than the designer's)
    await page.addStyleTag({ content: "button, input { font-family: ui-monospace, 'DejaVu Sans Mono', monospace !important; }" })
    const ot = page.getByRole('button', { name: 'Old Testament' })
    const nt = page.getByRole('button', { name: 'New Testament' })
    await expect(nt).toBeVisible({ timeout: 60_000 })
    for (const tab of [ot, nt]) {
      const fit = await tab.evaluate((el) => {
        const r = el.getBoundingClientRect()
        const row = el.parentElement?.parentElement // the flex row that holds the search box and the tab group
        const rowRect = row?.getBoundingClientRect()
        return {
          client: el.clientWidth,
          scroll: el.scrollWidth,
          clientH: el.clientHeight,
          scrollH: el.scrollHeight,
          left: r.left,
          right: r.right,
          height: r.height,
          rowRight: rowRect?.right ?? r.right,
          rowOverflow: row ? row.scrollWidth - row.clientWidth : 0
        }
      })
      // the text is not clipped or wrapped, and the whole button is on screen
      expect(fit.scroll, `label wider than its button: ${JSON.stringify(fit)}`).toBeLessThanOrEqual(fit.client)
      // the label stays on one line: a label that wraps in a fixed-height button spills out of it
      expect(fit.scrollH, `label taller than its button (wrapped): ${JSON.stringify(fit)}`).toBeLessThanOrEqual(fit.clientH)
      expect(fit.left).toBeGreaterThanOrEqual(0)
      expect(fit.right).toBeLessThanOrEqual(width)
      // and inside the row that holds it (it is not pushed out of its container, nor does the row scroll sideways)
      expect(fit.right, `button sticks out of its row: ${JSON.stringify(fit)}`).toBeLessThanOrEqual(fit.rowRight + 1)
      expect(fit.rowOverflow, `row scrolls sideways: ${JSON.stringify(fit)}`).toBeLessThanOrEqual(0)
      expect(fit.height).toBeLessThan(60)
    }
    const shot = testInfo.outputPath(`books-tabs-${width}.png`)
    await page.screenshot({ path: shot })
    await testInfo.attach(`books-tabs-${width}`, { path: shot, contentType: 'image/png' })
  })
}
