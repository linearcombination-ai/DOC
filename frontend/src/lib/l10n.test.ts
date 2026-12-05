// DOC's own frontend is also the frontend of DOC's own (Python) stack, which has no catalog route: there the page must be English with no request and no picker.
// The platform's stack announces the route with PUBLIC_L10N_WEB=true; only then does the page ask for its languages, and a failed answer is English again.
import { afterEach, describe, expect, it, vi } from 'vitest'
import { get } from 'svelte/store'

async function load(env: Record<string, string>, fetchStub: ReturnType<typeof vi.fn>) {
  vi.resetModules()
  vi.doMock('$env/dynamic/public', () => ({ env }))
  vi.stubGlobal('fetch', fetchStub)
  return import('./l10n')
}

afterEach(() => {
  vi.unstubAllGlobals()
  vi.doUnmock('$env/dynamic/public')
})

describe("DOC's own frontend, language setup", () => {
  it('reads English from the bundle and makes no request where the catalog route is not announced', async () => {
    const fetchStub = vi.fn()
    const { initL10n, t, languages, language } = await load({ PUBLIC_BACKEND_API_URL: 'http://api' }, fetchStub)
    expect(initL10n()).toBeUndefined()
    await Promise.resolve()
    expect(fetchStub).not.toHaveBeenCalled()
    expect(get(languages)).toEqual([{ code: 'en', name: 'English' }]) // one language: the picker renders nothing
    expect(get(language)).toBe('en')
    expect(get(t)('doc_select_books')).toBe('Select books')
    expect(get(t)('common_step_of', { current: 2, total: 4 })).toBe('Step 2 of 4')
    expect(get(t)('doc_items_hidden', { count: 3 })).toBe('(3) items hidden')
  })

  it('asks the API for its languages when the route is announced, and stays English when the answer fails', async () => {
    const fetchStub = vi.fn().mockRejectedValue(new Error('network down'))
    const { initL10n, languages, t } = await load({ PUBLIC_BACKEND_API_URL: 'http://api', PUBLIC_L10N_WEB: 'true' }, fetchStub)
    await initL10n()
    expect(fetchStub).toHaveBeenCalledWith('http://api/l10n/web/languages')
    expect(get(languages)).toEqual([{ code: 'en', name: 'English' }])
    expect(get(t)('common_next')).toBe('Next')
  })
})
