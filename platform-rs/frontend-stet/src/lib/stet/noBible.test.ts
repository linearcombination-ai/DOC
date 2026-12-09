// The early warning of the STET page: a language that has no Bible text in the catalog is flagged when it is chosen, and one that has a Bible (vi) is not.
import { afterEach, describe, expect, it, vi } from 'vitest'
import { get } from 'svelte/store'
import { lackingBible } from './noBible'
import { languagesLackingBibleStore, loadNoBibleLanguages, noBibleLanguagesStore } from './stores/NoBibleStore'
import { lang0CodeAndNameStore, lang1CodeAndNameStore } from './stores/LanguagesStore'
import { getLanguagesWithoutBible } from '../api/api'
import stet from '../../../../crates/doc-l10n/catalog/web/stet/en.json'

// what the API answered for the captain's catalog: Papuan Malay has only tn, tq and tw
const WITHOUT_BIBLE = ['pmy']

describe('which of the chosen languages have no Bible text', () => {
  it('flags Papuan Malay (no Bible in the catalog), with its name', () => {
    expect(lackingBible(['pmy, Papuan Malay'], WITHOUT_BIBLE)).toEqual([['pmy', 'Papuan Malay']])
  })
  it('does not flag Vietnamese (a Bible), nor English', () => {
    expect(lackingBible(['vi, Tiếng Việt (Vietnamese)'], WITHOUT_BIBLE)).toEqual([])
    expect(lackingBible(['en, English'], WITHOUT_BIBLE)).toEqual([])
  })
  it('flags only the one of the two chosen languages that lacks it (source vi, target pmy), and nothing before a choice or before the list is known', () => {
    expect(lackingBible(['vi, Tiếng Việt (Vietnamese)', 'pmy, Papuan Malay'], WITHOUT_BIBLE)).toEqual([['pmy', 'Papuan Malay']])
    expect(lackingBible(['', null, undefined], WITHOUT_BIBLE)).toEqual([])
    expect(lackingBible(['pmy, Papuan Malay'], [])).toEqual([])
  })
  it('keeps a comma in the name and flags a language once', () => {
    expect(lackingBible(['pmy, Malay, Papuan', 'pmy, Malay, Papuan'], WITHOUT_BIBLE)).toEqual([['pmy', 'Malay, Papuan']])
  })
  it('has a message that names the language and says a STET document cannot be made with it', () => {
    expect(stet.stet_no_bible).toContain('{language}')
    expect(stet.stet_no_bible).toContain('STET document cannot be made')
  })
})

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

  it('asks the API once, reads {"lang_codes": [...]} and keeps no list when the API cannot answer (then no warning is shown)', async () => {
    const ok = vi.fn(async () => new Response(JSON.stringify({ lang_codes: ['pmy', 'xyz'] }), { status: 200 }))
    vi.stubGlobal('fetch', ok)
    expect(await getLanguagesWithoutBible('http://api')).toEqual(['pmy', 'xyz'])
    expect(ok).toHaveBeenCalledWith('http://api/stet/languages_without_bible')
    await loadNoBibleLanguages('http://api')
    await loadNoBibleLanguages('http://api')
    expect(get(noBibleLanguagesStore)).toEqual(['pmy', 'xyz'])
    expect(ok).toHaveBeenCalledTimes(2) // one for the direct call above, one for the two loads
    vi.stubGlobal('fetch', vi.fn(async () => new Response('', { status: 503 })))
    await expect(getLanguagesWithoutBible('http://api')).rejects.toThrow()
  })
})
