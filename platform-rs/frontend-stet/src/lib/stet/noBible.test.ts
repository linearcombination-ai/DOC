// The early warning of the STET page: a language that has no Bible text in the catalog is flagged when it is chosen, and one that has a Bible (vi) is not. The check, the fetch and the
// stores are the kit's (frontend-kit/src/noBible.test.ts); this file checks STET's own route, stores and message.
import { afterEach, describe, expect, it, vi } from 'vitest'
import { get } from 'svelte/store'
import { languagesLackingBibleStore, loadNoBibleLanguages, noBibleLanguagesStore } from './stores/NoBibleStore'
import { lang0CodeAndNameStore, lang1CodeAndNameStore } from './stores/LanguagesStore'
import stet from '../../../../crates/doc-l10n/catalog/web/stet/en.json'

// what the API answered for the captain's catalog: Papuan Malay has only tn, tq and tw
const WITHOUT_BIBLE = ['pmy']

describe('the store of the page', () => {
  afterEach(() => {
    vi.unstubAllGlobals()
    noBibleLanguagesStore.set([])
    lang0CodeAndNameStore.set('')
    lang1CodeAndNameStore.set('')
  })

  it('warns when the target chosen is Papuan Malay and not when it is Vietnamese', () => {
    noBibleLanguagesStore.set(WITHOUT_BIBLE)
    lang0CodeAndNameStore.set('vi, Tiếng Việt (Vietnamese)')
    expect(get(languagesLackingBibleStore)).toEqual([])
    lang1CodeAndNameStore.set('pmy, Papuan Malay')
    expect(get(languagesLackingBibleStore)).toEqual([['pmy', 'Papuan Malay']])
    lang1CodeAndNameStore.set('en, English')
    expect(get(languagesLackingBibleStore)).toEqual([])
  })

  it("asks STET's route once and keeps what it answers", async () => {
    const ok = vi.fn(async () => new Response(JSON.stringify({ lang_codes: ['pmy', 'xyz'] }), { status: 200 }))
    vi.stubGlobal('fetch', ok)
    await loadNoBibleLanguages('http://api')
    await loadNoBibleLanguages('http://api')
    expect(get(noBibleLanguagesStore)).toEqual(['pmy', 'xyz'])
    expect(ok).toHaveBeenCalledTimes(1)
    expect(ok).toHaveBeenCalledWith('http://api/stet/languages_without_bible')
  })
})

describe('the words', () => {
  it('name the language and say a STET document cannot be made with it', () => {
    expect(stet.stet_no_bible).toContain('{language}')
    expect(stet.stet_no_bible).toContain('STET document cannot be made')
  })
})
