// The early warning the STET and Passages pages share (the kit's `noBible.ts`): which of the chosen languages have no Bible text, the one fetch that takes the route as a parameter,
// and the store pair an app builds from its route and its selection. The pages' own tests (frontend-stet, frontend-passages) check each app's route, message and stores.
import { afterEach, describe, expect, it, vi } from 'vitest'
import { get, writable } from 'svelte/store'
import { createNoBible, getLanguagesWithoutBible, lackingBible } from './noBible'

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
  it('flags only the one of the two chosen languages that lacks it (vi and pmy), and nothing before a choice or before the list is known', () => {
    expect(lackingBible(['vi, Tiếng Việt (Vietnamese)', 'pmy, Papuan Malay'], WITHOUT_BIBLE)).toEqual([['pmy', 'Papuan Malay']])
    expect(lackingBible(['', null, undefined], WITHOUT_BIBLE)).toEqual([])
    expect(lackingBible(['pmy, Papuan Malay'], [])).toEqual([])
  })
  it('keeps a comma in the name and flags a language once', () => {
    expect(lackingBible(['pmy, Malay, Papuan', 'pmy, Malay, Papuan'], WITHOUT_BIBLE)).toEqual([['pmy', 'Malay, Papuan']])
  })
})

describe('the fetch and the stores of an app', () => {
  afterEach(() => {
    vi.unstubAllGlobals()
    vi.restoreAllMocks()
  })

  it('reads {"lang_codes": [...]} from the route it is given, and throws when the API refuses', async () => {
    const ok = vi.fn(async () => new Response(JSON.stringify({ lang_codes: ['pmy', 'xyz', 7] }), { status: 200 }))
    vi.stubGlobal('fetch', ok)
    expect(await getLanguagesWithoutBible('http://api', '/passages/languages_without_bible')).toEqual(['pmy', 'xyz'])
    expect(ok).toHaveBeenCalledWith('http://api/passages/languages_without_bible')
    expect(await getLanguagesWithoutBible('http://api', '/stet/languages_without_bible')).toEqual(['pmy', 'xyz'])
    expect(ok).toHaveBeenLastCalledWith('http://api/stet/languages_without_bible')
    vi.stubGlobal('fetch', vi.fn(async () => new Response('', { status: 503 })))
    await expect(getLanguagesWithoutBible('http://api', '/stet/languages_without_bible')).rejects.toThrow()
  })

  it('asks once, warns for the selected language that lacks a Bible, and keeps no list when the API cannot answer', async () => {
    const selected = writable<string[]>([])
    const noBible = createNoBible('/passages/languages_without_bible', selected)
    const ok = vi.fn(async () => new Response(JSON.stringify({ lang_codes: WITHOUT_BIBLE }), { status: 200 }))
    vi.stubGlobal('fetch', ok)
    await noBible.load('http://api')
    await noBible.load('http://api')
    expect(ok).toHaveBeenCalledTimes(1)
    expect(get(noBible.withoutBible)).toEqual(WITHOUT_BIBLE)
    selected.set(['vi, Tiếng Việt (Vietnamese)'])
    expect(get(noBible.lacking)).toEqual([])
    selected.set(['vi, Tiếng Việt (Vietnamese)', 'pmy, Papuan Malay'])
    expect(get(noBible.lacking)).toEqual([['pmy', 'Papuan Malay']])
    // a failed answer shows nothing, and is asked again the next time
    const down = createNoBible('/stet/languages_without_bible', writable(['pmy, Papuan Malay']))
    vi.stubGlobal('fetch', vi.fn(async () => new Response('', { status: 503 })))
    vi.spyOn(console, 'error').mockImplementation(() => {})
    await down.load('http://api')
    expect(get(down.lacking)).toEqual([])
    vi.stubGlobal('fetch', ok)
    await down.load('http://api')
    expect(get(down.lacking)).toEqual([['pmy', 'Papuan Malay']])
  })
})
