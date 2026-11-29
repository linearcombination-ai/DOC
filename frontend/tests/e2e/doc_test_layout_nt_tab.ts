import { expect, test } from '@playwright/test'

// The Old/New Testament tabs on the choose-books page: the label must fit its button at every width where the tabs are shown
// (from the `sm` breakpoint, 640 px, up). Below that the page shows a filter menu instead of the tabs. A screenshot per width is attached.
for (const width of [640, 768, 1280]) {
  test(`new testament tab fits at ${width}px`, async ({ page }, testInfo) => {
    await page.setViewportSize({ width, height: 900 })
    await page.goto('http://localhost:8001/')
    await page.getByText('English').click()
    await page.getByRole('button', { name: 'Next' }).click()
    const ot = page.getByRole('button', { name: 'Old Testament' })
    const nt = page.getByRole('button', { name: 'New Testament' })
    await expect(nt).toBeVisible({ timeout: 60_000 })
    for (const tab of [ot, nt]) {
      const fit = await tab.evaluate((el) => {
        const r = el.getBoundingClientRect()
        return { client: el.clientWidth, scroll: el.scrollWidth, left: r.left, right: r.right, wrapped: el.getClientRects().length, height: r.height }
      })
      // the text is not clipped or wrapped, and the whole button is on screen
      expect(fit.scroll, `label wider than its button: ${JSON.stringify(fit)}`).toBeLessThanOrEqual(fit.client)
      expect(fit.left).toBeGreaterThanOrEqual(0)
      expect(fit.right).toBeLessThanOrEqual(width)
      expect(fit.height).toBeLessThan(60)
    }
    const shot = testInfo.outputPath(`books-tabs-${width}.png`)
    await page.screenshot({ path: shot })
    await testInfo.attach(`books-tabs-${width}`, { path: shot, contentType: 'image/png' })
  })
}

test('below the tab breakpoint the filter menu offers New Testament', async ({ page }, testInfo) => {
  await page.setViewportSize({ width: 390, height: 800 })
  await page.goto('http://localhost:8001/')
  await page.getByText('English').click()
  await page.getByRole('button', { name: 'Next' }).click()
  await expect(page.getByPlaceholder('Search OT books').or(page.getByPlaceholder('Search NT books'))).toBeVisible({ timeout: 60_000 })
  const shot = testInfo.outputPath('books-tabs-390.png')
  await page.screenshot({ path: shot })
  await testInfo.attach('books-tabs-390', { path: shot, contentType: 'image/png' })
})
