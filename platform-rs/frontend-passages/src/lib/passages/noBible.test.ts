// The early warning of the Passages pages: a language that has no Bible text in the catalog is flagged when it is chosen (pmy), one that has a Bible is not (en, vi), and the warning
// is only a note: Generate stays enabled (Passages still builds the document, with empty cells, a note at the top and a warning in the file). The check, the fetch and the stores are the
// kit's (frontend-kit/src/noBible.test.ts, which frontend-stet's vitest runs); this file checks Passages' own route, stores, message and the page.
import { afterEach, describe, expect, it, vi } from 'vitest'
import { get } from 'svelte/store'
import { languagesLackingBibleStore, loadNoBibleLanguages, noBibleLanguagesStore } from './stores/NoBibleStore'
import { languagesClickedOrderStore } from './stores/LanguagesStore'
import generatePage from '../../routes/passages/settings/GenerateDocument.svelte?raw'
import warningComponent from './NoBibleWarning.svelte?raw'
import passages from '../../../../crates/doc-l10n/catalog/web/passages/en.json'

// what the API answered for the captain's catalog: Papuan Malay has only tn, tq and tw
const WITHOUT_BIBLE = ['pmy']

describe('the stores of the page', () => {
  afterEach(() => {
    vi.unstubAllGlobals()
    noBibleLanguagesStore.set([])
    languagesClickedOrderStore.set([])
  })

  it('shows the warning for Papuan Malay and not for English or Vietnamese', () => {
    noBibleLanguagesStore.set(WITHOUT_BIBLE)
    languagesClickedOrderStore.set(['en, English'])
    expect(get(languagesLackingBibleStore)).toEqual([])
    languagesClickedOrderStore.set(['en, English', 'vi, Tiếng Việt (Vietnamese)'])
    expect(get(languagesLackingBibleStore)).toEqual([])
    languagesClickedOrderStore.set(['pmy, Papuan Malay'])
    expect(get(languagesLackingBibleStore)).toEqual([['pmy', 'Papuan Malay']])
  })

  it('names only the language that lacks the Bible when two are chosen, and not before any is chosen or before the list is known', () => {
    languagesClickedOrderStore.set(['vi, Tiếng Việt (Vietnamese)', 'pmy, Papuan Malay'])
    expect(get(languagesLackingBibleStore)).toEqual([]) // the API has not answered yet
    noBibleLanguagesStore.set(WITHOUT_BIBLE)
    expect(get(languagesLackingBibleStore)).toEqual([['pmy', 'Papuan Malay']])
    languagesClickedOrderStore.set([])
    expect(get(languagesLackingBibleStore)).toEqual([])
  })

  it("asks Passages' own route once and keeps what it answers", async () => {
    const ok = vi.fn(async () => new Response(JSON.stringify({ lang_codes: ['pmy'] }), { status: 200 }))
    vi.stubGlobal('fetch', ok)
    await loadNoBibleLanguages('http://api')
    await loadNoBibleLanguages('http://api')
    expect(get(noBibleLanguagesStore)).toEqual(['pmy'])
    expect(ok).toHaveBeenCalledTimes(1)
    expect(ok).toHaveBeenCalledWith('http://api/passages/languages_without_bible')
  })
})

describe('the words and the page', () => {
  it('name the language and say the document can still be made, with empty cells (not that it cannot be made)', () => {
    expect(passages.passages_no_bible).toContain('{language}')
    expect(passages.passages_no_bible).toContain('can still make this document')
    expect(passages.passages_no_bible).toContain('empty')
    expect(passages.passages_no_bible).not.toContain('cannot')
  })

  it('shows the note above the generate button and does not gate the button on it (Generate stays enabled)', () => {
    const source = generatePage
    expect(source).toContain('<NoBibleWarning />')
    expect(source.indexOf('<NoBibleWarning />')).toBeLessThan(source.indexOf("$t('common_generate_file')"))
    expect(source).not.toContain('languagesLackingBibleStore') // STET gates its button on this store; Passages does not
    expect(warningComponent).toContain('blocking={false}')
  })
})
