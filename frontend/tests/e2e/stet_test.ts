import { expect, test } from '@playwright/test'

// Group tests with specific settings
test.describe('Desktop Tests', () => {
  test.use({
    viewport: {
      height: 700,
      width: 1200
    }
  })

  test('stet', async ({ page }) => {
    await page.goto('http://localhost:8001/stet')
    await page.getByLabel('English (en)').check()
    await page.getByRole('button', { name: 'Next' }).click()
    await page.getByText('Cebuano').click()
    await page.getByRole('button', { name: 'Next' }).click()
    await page.getByRole('button', { name: 'Generate File' }).click()
  })

  test('french stet', async ({ page }) => {
    await page.goto('http://localhost:8001/stet')
    await page.getByText('Français (French)').click()
    await page.getByRole('button', { name: 'Next' }).click()
    await page.getByText('Cebuano (ceb)').click()
    await page.getByRole('button', { name: 'Next' }).click()
    await page.getByRole('button', { name: 'Generate File' }).click()
  })

  test('search by language code', async ({ page }) => {
    await page.goto('http://localhost:8001/stet')
    await page.getByText('Português Brasileiro (').click()
    await page.getByRole('button', { name: 'Next' }).click()
    await page.getByRole('button', { name: 'Heart' }).click()
    await page.getByLabel('Search Heart Languages').click()
    await page.getByLabel('Search Heart Languages').fill('sxw')
    await page.getByText('Sègbé').click()
    await page.getByRole('button', { name: 'Next' }).click()
    await expect(page.getByText('Sègbé(sxw-x-segbe)')).toBeVisible()
  })

  test('next then back and edit', async ({ page }) => {
    await page.goto('http://localhost:8001/stet')
    await page.getByText('English').click()
    await page.getByRole('button', { name: 'Next' }).click()
    await page.getByRole('button', { name: 'Back' }).click()
    await page.getByRole('button', { name: 'Next' }).click()
    await page.getByText('Bichelamar (Bislama)').click()
    await page.getByRole('button', { name: 'Next' }).click()
    await page.getByRole('link', { name: 'Target Language' }).click()
    await page.getByRole('link', { name: 'Source Language' }).click()
    await page.getByRole('button', { name: 'Next' }).click()
    await page.getByRole('button', { name: 'Next' }).click()
    await page.getByRole('button', { name: 'Back' }).click()
    await page.getByRole('button', { name: 'Back' }).click()
    await page.getByRole('button', { name: 'Next' }).click()
    await page.getByRole('button', { name: 'Edit' }).click()
    await page.getByRole('button', { name: 'Edit' }).click()
    await page.getByRole('button', { name: 'Next' }).click()
    await page.getByLabel('Email me a copy of my').check()
    await page.getByPlaceholder('Type email address here (').click()
    await page.getByPlaceholder('Type email address here (').fill('fake@example.com')
    await page.getByRole('button', { name: 'Submit' }).click()
    await page.getByRole('button', { name: 'Generate File' }).click()
  })

  test('tok pisin input language', async ({ page }) => {
    await page.goto('http://localhost:8001/stet')
    await page.getByText('Tok Pisin').click()
    await page.getByRole('button', { name: 'Next' }).click()
    await page.getByLabel('English (en)').check()
    await page.getByRole('button', { name: 'Next' }).click()
    await page.getByRole('button', { name: 'Generate File' }).click()
  })

  test('stet passages available when not in production', async ({ page }) => {
    // log every request to the backend endpoint
    page.on('request', (req) => {
      if (req.url().includes('/stet/source_languages')) {
        console.log('Request headers:', req.headers())
      }
    })
    // add console output to test output
    page.on('console', (msg) => {
      console.log('PAGE LOG:', msg.text())
    })
    // mock header for test
    await page.route('**/stet/source_languages', (route) => {
      const headers = {
        ...route.request().headers(),
        'x-is-production': 'false'
      }
      route.continue({ headers })
    })
    await page.goto('http://localhost:8001/stet')
    await expect(page.getByText('English')).toBeVisible({ timeout: 64_000 })
    await expect(page.getByText('Tok Pisin')).toBeVisible({ timeout: 64_000 })
  })

  test('stet input docs available in production should be limited to those with 4th column and in [en, es-419, pt-br]', async ({
    page
  }) => {
    // log every request to the backend endpoint
    page.on('request', (req) => {
      if (req.url().includes('/stet/source_languages')) {
        console.log('Request headers:', req.headers())
      }
    })
    // add console output to test output
    page.on('console', (msg) => {
      console.log('PAGE LOG:', msg.text())
    })
    // mock header for test
    await page.route('**/stet/source_languages', (route) => {
      const headers = {
        ...route.request().headers(),
        'x-is-production': 'true'
      }
      route.continue({ headers })
    })
    await page.goto('http://localhost:8001/stet')
    await expect(page.getByText('English')).toBeVisible({ timeout: 64_000 })
    await expect(page.getByText('Tok Pisin')).not.toBeVisible({ timeout: 64_000 })
  })
})

test('test ceb, vi, bu, present', async ({ page }) => {
  await page.goto('http://localhost:8001/stet')
  await expect(page.getByRole('main')).toContainText('Cebuano')
  await expect(page.getByRole('main')).toContainText('Tiếng Việt (Vietnamese)')
  await expect(page.getByRole('main')).toContainText('Wikang Tagalog')
  await expect(page.getByRole('main')).toContainText('български език (Bulgarian)')
  await page.getByText('Cebuano').click()
  await page.getByRole('button', { name: 'Next' }).click()
  await page.getByText('Wikang Tagalog').click()
  await page.getByRole('button', { name: 'Next' }).click()
  await expect(page.getByRole('main')).toContainText('Optional Settings')
  await expect(page.getByRole('main')).toContainText('Increase line spacing ')
  await page.getByRole('button', { name: 'Generate File' }).click()
})
