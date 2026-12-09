import { expect, test } from '@playwright/test'

test('book name correction happened for pt-br, 1co', async ({ page }) => {
  await page.goto('http://localhost:8001/')
  await page.getByText('Português Brasileiro (').click()
  await page.getByRole('button', { name: 'Next' }).click()
  await page.getByLabel('Coríntios 1co').check()
  await expect(page.locator('body')).toContainText('1 Coríntios')
})

// Translation Words definitions: when Translation Words is among the chosen resource types the settings page offers three choices (a group of radio buttons): link to the
// definitions online (the default, nothing is included), include the definitions of the words used in the chosen books, include all the definitions. The choice travels in the
// request as `tw_mode`. (The old "Limit TW words" switch is gone: it limited the words and so broke the cross references; `limit_words` is no longer sent.)
test('translation words choice: three radios with Translation Words chosen, none without it, the link is the default and the request carries the choice', async ({
  page
}) => {
  const group = () => page.getByRole('group', { name: 'Translation Words definitions' })
  await page.goto('http://localhost:8001/')
  await page.getByText('Cebuano').click()
  await page.getByRole('button', { name: 'Next' }).click()
  await page.getByText('Mateo').click()
  await page.getByRole('button', { name: 'Next' }).click()
  await page.getByText('Unlocked Literal Bible ulb').click()
  await page.getByText('Translation Words').click()
  await page.getByRole('button', { name: 'Next' }).click()
  // with Translation Words (and the Bible) chosen: the three radios, the link chosen
  await expect(group()).toBeVisible()
  await expect(group().getByRole('radio')).toHaveCount(3)
  await expect(group().getByRole('radio', { name: 'Link to the definitions online' })).toBeChecked()
  await expect(
    group().getByRole('radio', {
      name: 'Include the definitions of the words used in the chosen books'
    })
  ).not.toBeChecked()
  await expect(
    group().getByRole('radio', { name: 'Include all the definitions' })
  ).not.toBeChecked()
  // the choice is kept while the wizard is open
  await group().getByRole('radio', { name: 'Include all the definitions' }).check()
  await page.getByRole('link', { name: 'Resources' }).click()
  await page.getByRole('button', { name: 'Next' }).click()
  await expect(group().getByRole('radio', { name: 'Include all the definitions' })).toBeChecked()
  // without the Bible the words can still be chosen (the page offers the same three)
  await page.getByRole('link', { name: 'Resources' }).click()
  await page.getByLabel('Unlocked Literal Bible ulb').uncheck()
  await page.getByRole('button', { name: 'Next' }).click()
  await expect(group().getByRole('radio')).toHaveCount(3)
  // without Translation Words there is no choice
  await page.getByRole('link', { name: 'Resources' }).click()
  await page.getByLabel('Unlocked Literal Bible ulb').check()
  await page.getByLabel('Translation Words tw').uncheck()
  await page.getByRole('button', { name: 'Next' }).click()
  await expect(group()).toHaveCount(0)
  await expect(page.getByRole('main')).not.toContainText('Translation Words definitions')
  // back with the words: the choice is offered again, and the request carries it (the answer is a stub, no document is made)
  await page.getByRole('link', { name: 'Resources' }).click()
  await page.getByLabel('Translation Words tw').check()
  await page.getByRole('button', { name: 'Next' }).click()
  await group()
    .getByRole('radio', { name: 'Include the definitions of the words used in the chosen books' })
    .check()
  let body: Record<string, unknown> = {}
  await page.route(/\/documents(_docx)?$/, (route) => {
    body = route.request().postDataJSON() as Record<string, unknown>
    return route.fulfill({ status: 500, json: { detail: 'stubbed by the test' } })
  })
  await page.getByRole('button', { name: 'Generate File' }).click()
  await expect.poll(() => body.tw_mode).toBe('include_used')
  expect(body).not.toHaveProperty('limit_words')
})

test('ordering of books in document title(s) and body', async ({ page }) => {
  await page.goto('http://localhost:8001/')
  await page.getByLabel('Search Gateway Languages').click()
  await page.getByLabel('Search Gateway Languages').fill('tpi')
  await page.getByText('Tok Pisin').click()
  await page.getByRole('button', { name: 'Heart' }).click()
  await page.getByLabel('Search Heart Languages').click()
  await page.getByLabel('Search Heart Languages').fill('ont')
  await page.getByText('Ontenu').click()
  await page.getByRole('button', { name: 'Next' }).click()
  await page.getByText('Efesus').click({ timeout: 32_000 })
  await page.getByRole('button', { name: 'Next' }).click()
  await page.getByText('Unlocked Literal Bible').first().click()
  await page.getByText('Regular').click()
  await page.getByRole('button', { name: 'Next' }).click()
  await page.getByRole('radio', { name: 'PDF' }).click()
  await page.getByText('Interleave content by chapter').click()
  await page.getByRole('button', { name: 'Generate File' }).click()
  // Wait for the "View HTML Online" button to appear and become visible
  const viewHtmlButton = page.getByRole('button', { name: 'View HTML Online' })
  await viewHtmlButton.waitFor({ state: 'visible' })
  // Start waiting for the popup BEFORE clicking
  const page1Promise = page.waitForEvent('popup')
  // Click to trigger the popup
  await viewHtmlButton.click()
  // Get the new popup page
  const page1 = await page1Promise
  // Perform text expectations on the popup page
  await expect(page1.locator('body')).toContainText(
    'Tok Pisin (Tok Pisin): Unlocked Literal Bible for Efesus'
  )
  await expect(page1.locator('body')).toContainText('Ontenu (Ontenu): Regular for Efeses')

  const headings = await page1.locator('h2').allTextContents()
  // Ensure expected headings are present
  expect(headings).toContain('Efesus')
  expect(headings).toContain('Efeses')

  // Order assertions
  // Find the positions of each
  const index1 = headings.indexOf('Efesus')
  const index2 = headings.indexOf('Efeses')

  // Ensure all were found
  expect(index1).not.toBe(-1)
  expect(index2).not.toBe(-1)

  // Check the order
  expect(index1).toBeLessThan(index2)
})
