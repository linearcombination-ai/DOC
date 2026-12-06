// The message loader of the kit (run by `npm run test:unit` in frontend-stet, whose vitest config includes the kit): per-string fallback, ICU plurals and
// placeholders, the real catalog files of the Rust crate doc-l10n, the choice of a language, the stored choice, <html lang dir>, a change without a reload.
import { readFileSync } from 'node:fs'
import { dirname, resolve } from 'node:path'
import { fileURLToPath } from 'node:url'
import { describe, expect, it } from 'vitest'
import { get } from 'svelte/store'
import { createL10n } from './createL10n'
import { directionOf, formatMessage, isTraditionalChinese, matchLanguage, readStored, STORAGE_KEY, translator, writeStored } from './messages'
import { englishNameOf, filterLanguages, fold } from './filterLanguages'
import { TASK_STATE_IDS, taskStateText } from './taskStates'
import common from '$catalog/common/en.json'
import passages from '$catalog/passages/en.json'
import stet from '$catalog/stet/en.json'
import commonFr from '$catalog/common/draft/fr.json'
import passagesFr from '$catalog/passages/draft/fr.json'
import stetFr from '$catalog/stet/draft/fr.json'

const en = { a_one: 'Back', a_two: '{n, plural, =0 {no items} one {# item} other {# items}} selected', a_three: 'Hello {name}', a_four: "Reviewers' Guide, {x} 'quoted'" }

describe('per string, English is the fallback', () => {
  it('uses the language\'s message when there is one, English when there is not', () => {
    const t = translator(en, { a_one: 'Retour' }, 'fr')
    expect(t('a_one')).toBe('Retour')
    expect(t('a_three', { name: 'Ann' })).toBe('Hello Ann')
  })

  it('falls back to English for a message that does not parse or cannot be filled, and to the id for an unknown id', () => {
    const t = translator(en, { a_one: '{broken', a_three: 'Bonjour {nom}' }, 'fr')
    expect(t('a_one')).toBe('Back')
    expect(t('a_three', { name: 'Ann' })).toBe('Hello Ann') // the translation asks for `nom`, which is not passed
    expect(t('nope' as 'a_one')).toBe('nope')
  })

  it('English alone (no served catalog) is the English text', () => {
    const t = translator(en, null, 'en')
    expect(t('a_one')).toBe('Back')
  })

  it('reads ICU the way the Rust engine does: plural by the language\'s rules, =0, #, quotes', () => {
    const t = translator(en, null, 'en')
    expect([0, 1, 2].map((n) => t('a_two', { n }))).toEqual(['no items selected', '1 item selected', '2 items selected'])
    expect(t('a_four', { x: 'y' })).toBe("Reviewers' Guide, y 'quoted'")
    const ru = '{n, plural, one {# книга} few {# книги} many {# книг} other {# книги}}'
    expect([1, 2, 5, 21].map((n) => formatMessage(ru, 'ru', { n }))).toEqual(['1 книга', '2 книги', '5 книг', '21 книга'])
    const hi = translator(en, { a_two: '{n, plural, one {# आइटम} other {# आइटम}}' }, 'hi')
    expect(hi('a_two', { n: 2 })).toBe('2 आइटम')
  })

  it('a bad language tag never throws', () => {
    expect(translator(en, { a_one: 'x' }, 'not a tag!!')('a_one')).toBe('x')
  })
})

describe('the real catalog files', () => {
  const english = { ...common, ...passages, ...stet } as Record<string, string>
  const french = { ...commonFr, ...passagesFr, ...stetFr } as Record<string, string>
  // the arguments of a message (a plural's branches hold words, not placeholders)
  const names = (s: string) => [...s.matchAll(/plural/.test(s) ? /\{(\w+), plural/g : /\{(\w+)\}/g)].map((m) => m[1]).filter((n): n is string => !!n)

  it('formats every English message with the values its placeholders ask for', () => {
    const t = translator(english, null, 'en')
    for (const [id, text] of Object.entries(english)) {
      const values = Object.fromEntries(names(text).map((n) => [n, n === 'count' || n === 'current' || n === 'total' ? 2 : 'x']))
      expect(() => t(id, values), id).not.toThrow()
      expect(t(id, values), id).not.toBe(id)
    }
  })

  it('formats every French draft: the same ids, the same placeholders', () => {
    expect(Object.keys(french).sort()).toEqual(Object.keys(english).sort())
    const t = translator(english, french, 'fr')
    for (const [id, text] of Object.entries(french)) {
      expect(new Set(names(text)), id).toEqual(new Set(names(english[id] ?? '')))
      const values = Object.fromEntries(names(text).map((n) => [n, n === 'count' ? 2 : 'x']))
      expect(formatMessage(text, 'fr', values), id).not.toBeNull()
      expect(t(id, values), id).toBe(formatMessage(text, 'fr', values)) // the draft is what is shown (a cognate may equal the English)
    }
  })

  it('writes the English the pages showed before the catalog existed', () => {
    const t = translator(english, null, 'en')
    expect(t('common_step_of', { current: 2, total: 3 })).toBe('Step 2 of 3')
    expect(t('passages_items_hidden', { count: 4 })).toBe('(4) items hidden')
    expect([0, 1, 2].map((count) => t('passages_loading_books', { count }))).toEqual([
      'Acquiring and analyzing books available for language chosen, please be patient',
      'Acquiring and analyzing books available for language chosen, please be patient',
      'Acquiring and analyzing books available for languages chosen, please be patient'
    ])
    expect(t('passages_loading_ot_rg', { group: 'RG3' })).toBe('Acquiring and loading OT survey RG3 passages, please be patient')
    expect(t('common_email_will_be_sent', { email: 'a@b.c' })).toBe('A copy of your file will be sent to a@b.c when it is ready.')
    expect(t('passages_add_nt_rg')).toBe("Add NT Survey Reviewers' Guide (RG) Passages")
    expect(t('common_error_failed')).toBe(
      "We're sorry. An error occurred. The document you requested may not yet be supported or we may have experienced an internal problem which we'll investigate. Please try another document request."
    )
  })

  it('knows every phrase of a job state, and shows an unknown one as it came', () => {
    const t = translator(english, null, 'en')
    for (const [phrase, id] of Object.entries(TASK_STATE_IDS)) expect(taskStateText(phrase, t), id).toBe(phrase)
    expect(taskStateText('SOMETHING NEW', t)).toBe('SOMETHING NEW')
    expect(taskStateText('Locating assets', translator(english, french, 'fr'))).toBe('Recherche des ressources')
  })
})

describe('which language', () => {
  const offered = ['en', 'es-419', 'fr', 'hi', 'id', 'ne', 'nl']
  it('matches the full tag, then the language, then any tag of the language', () => {
    expect(matchLanguage(['fr-CA', 'en'], offered)).toBe('fr')
    expect(matchLanguage(['es-MX'], offered)).toBe('es-419')
    expect(matchLanguage(['es-419'], offered)).toBe('es-419')
    expect(matchLanguage(['de', 'nl-BE'], offered)).toBe('nl')
    expect(matchLanguage(['de', 'pt'], offered)).toBeNull()
    expect(matchLanguage([], offered)).toBeNull()
  })
  it('reads the browser\'s tags that our codes spell differently: fil, ar, pt, zh-CN and zh-SG', () => {
    const gateways = ['en', 'arb', 'fr', 'pt-br', 'tl', 'zh']
    expect(matchLanguage(['fil'], gateways)).toBe('tl')
    expect(matchLanguage(['fil-PH'], gateways)).toBe('tl')
    expect(matchLanguage(['ar'], gateways)).toBe('arb')
    expect(matchLanguage(['ar-EG'], gateways)).toBe('arb')
    expect(matchLanguage(['pt'], gateways)).toBe('pt-br')
    expect(matchLanguage(['pt-BR'], gateways)).toBe('pt-br')
    expect(matchLanguage(['pt-PT'], gateways)).toBe('pt-br')
    expect(matchLanguage(['zh-CN'], gateways)).toBe('zh')
    expect(matchLanguage(['zh-SG'], gateways)).toBe('zh')
    expect(matchLanguage(['zh-Hans-CN'], gateways)).toBe('zh')
    expect(matchLanguage(['zh'], gateways)).toBe('zh')
    // an alias answers only an offered code: `pt` with no `pt-br` on offer is no match
    expect(matchLanguage(['pt', 'fr'], ['en', 'fr'])).toBe('fr')
    expect(matchLanguage(['fil'], ['en', 'fr'])).toBeNull()
    // es-ES still reaches es-419 by "any tag of the language"
    expect(matchLanguage(['es-ES'], ['en', 'es-419'])).toBe('es-419')
    expect(matchLanguage(['es'], ['en', 'es-419'])).toBe('es-419')
  })
  it('does not answer Traditional Chinese with the Simplified zh (no Traditional yet)', () => {
    const gateways = ['en', 'fr', 'zh']
    for (const tag of ['zh-TW', 'zh-HK', 'zh-MO', 'zh-Hant', 'zh-Hant-TW', 'zh_TW']) {
      expect(isTraditionalChinese(tag), tag).toBe(true)
      expect(matchLanguage([tag], gateways), tag).toBeNull()
    }
    expect(matchLanguage(['zh-TW', 'fr'], gateways)).toBe('fr') // the next of the reader's languages is looked at
    expect(isTraditionalChinese('zh-CN')).toBe(false)
    expect(isTraditionalChinese('en-TW')).toBe(false)
    // what the browser sends for Simplified Chinese is answered by zh, in any case: the server's parent chain agrees (zh-TW and zh-HK read English there, zh-CN and zh-SG read zh)
    for (const tag of ['zh-CN', 'zh-SG', 'zh-Hans', 'zh-Hans-CN', 'zh-cn', 'zh']) {
      expect(matchLanguage([tag], gateways), tag).toBe('zh')
    }
    for (const tag of ['zh-tw', 'zh-hk', 'zh-mo', 'zh-hant-hk']) {
      expect(matchLanguage([tag], gateways), tag).toBeNull()
    }
  })
  it('stays English when English comes first among the reader\'s languages', () => {
    expect(matchLanguage(['en-GB', 'fr'], offered)).toBeNull()
  })
  it('reads the direction of the language, or of its script', () => {
    expect(['en', 'es-419', 'fr', 'hi', 'id', 'ne', 'nl'].map(directionOf)).toEqual(Array(7).fill('ltr'))
    expect(['ar', 'fa', 'he', 'ur', 'ps-AF', 'pa-Arab', 'ku-Arab'].map(directionOf)).toEqual(Array(7).fill('rtl'))
    expect(directionOf('ur-Latn')).toBe('ltr')
    expect(directionOf('ur-deva')).toBe('ltr') // the script wins over the language
  })
  it('reads the three-letter ISO 639-3 codes of Arabic-script languages as right to left (arb is what the API and our gateway set call Standard Arabic)', () => {
    expect(['arb', 'ARB', 'pes', 'prs', 'pbt', 'pnb', 'apd', 'ary', 'arz', 'arb-Arab', 'ar-x-dcv'].map(directionOf)).toEqual(Array(11).fill('rtl'))
    expect(['arb-Latn', 'nl', 'es-419', 'zh', 'plt', 'pa', 'hy', 'ilo'].map(directionOf)).toEqual(Array(8).fill('ltr'))
  })
  it('serves the direction the language API flags for every language of the gateway set (the set the resolver reads: the flag file plus members_added), except a reviewed override', () => {
    // `direction` of the API is wrong for some Arabic-script codes (`pes` is flagged ltr and is Persian). A language the API flags wrongly goes in this list with the reviewed
    // direction and the reason; the list is checked both ways: an entry the flag file does not contradict is stale and fails, a disagreement not listed fails.
    const reviewedOverrides: Readonly<Record<string, { direction: 'ltr' | 'rtl'; reason: string }>> = {}
    const catalog = resolve(dirname(fileURLToPath(import.meta.url)), '../../../crates/doc-l10n/catalog')
    const flags = JSON.parse(readFileSync(resolve(catalog, 'gateway_flags.json'), 'utf8')).flags as Record<string, { direction: 'ltr' | 'rtl' }>
    const added = Object.keys(JSON.parse(readFileSync(resolve(catalog, 'gateway_aliases.json'), 'utf8')).members_added as Record<string, string>)
    const served = [...new Set([...Object.keys(flags), ...added])].sort()
    expect(served.length).toBeGreaterThanOrEqual(38)
    const unreviewed: string[] = []
    for (const code of served) {
      const api = flags[code]?.direction ?? 'ltr' // a member the API does not flag (nl) is left to right
      const override = reviewedOverrides[code]
      if (override && override.direction === api) unreviewed.push(`${code}: stale override (the API already says ${api})`)
      const wanted = override?.direction ?? api
      if (directionOf(code) !== wanted) unreviewed.push(`${code}: served ${directionOf(code)}, ${override ? 'reviewed' : 'the API flags'} ${wanted}`)
    }
    expect(unreviewed).toEqual([])
    expect(served.filter((c) => directionOf(c) === 'rtl')).toEqual(['arb', 'fa', 'ur'])
  })
})

describe('the stored choice', () => {
  it('is read and written, and a blocked storage never throws', () => {
    const memory = new Map<string, string>()
    const storage = { getItem: (k: string) => memory.get(k) ?? null, setItem: (k: string, v: string) => void memory.set(k, v) }
    expect(readStored(storage)).toBeNull()
    writeStored(storage, 'fr')
    expect(readStored(storage)).toBe('fr')
    expect(memory.get(STORAGE_KEY)).toBe('fr')
    const blocked = {
      getItem: () => {
        throw new Error('blocked')
      },
      setItem: () => {
        throw new Error('quota')
      }
    }
    expect(readStored(blocked)).toBeNull()
    expect(() => writeStored(blocked, 'fr')).not.toThrow()
    expect(readStored(null)).toBeNull()
  })
})

// ---------------------------------------------------------------- the app's instance, with a fake server

type Served = { requested: string; language: string; approval: string; version: string; messages: Record<string, string> }

function fakeServer(
  languages: { code: string; name: string }[],
  catalogs: Record<string, Record<string, string>>,
  calls: string[] = [],
  related: Record<string, { language: string; messages: Record<string, string> }> = {}
) {
  const fetchImpl = (async (input: string | URL | Request) => {
    const url = String(input)
    calls.push(url)
    const json = (body: unknown, ok = true) => ({ ok, json: async () => body }) as Response
    if (url.endsWith('/l10n/web/languages')) return json({ approval: 'draft', languages })
    const [rawCode = '', query] = (url.split('/l10n/web/catalog/')[1] ?? '').split('?')
    const code = decodeURIComponent(rawCode)
    const answer = query === 'related=1' ? related[code] : undefined
    if (answer) return json({ requested: code, language: answer.language, approval: 'draft', version: 'r0000001', messages: answer.messages, step: 'gateway' })
    const messages = catalogs[code]
    if (!messages) return json({ requested: code, language: 'en', approval: 'draft', version: '00000000', messages: {} } satisfies Served)
    return json({ requested: code, language: code, approval: 'draft', version: 'abcdef12', messages } satisfies Served)
  }) as typeof fetch
  return fetchImpl
}

const LANGS = [
  { code: 'en', name: 'English' },
  { code: 'fr', name: 'Français' },
  { code: 'nl', name: 'Nederlands' }
]

function app(over: Partial<Parameters<typeof createL10n<'a_one' | 'a_three'>>[0]> = {}) {
  const memory = new Map<string, string>()
  const storage = { getItem: (k: string) => memory.get(k) ?? null, setItem: (k: string, v: string) => void memory.set(k, v) } as Storage
  const documentElement = { lang: 'en', dir: 'ltr' }
  const l10n = createL10n({
    english: { a_one: 'Back', a_three: 'Hello {name}' },
    apiBase: 'http://api.test/',
    fetch: fakeServer(LANGS, { fr: { a_one: 'Retour' }, nl: { a_one: 'Terug', a_three: 'Hallo {name}' } }),
    storage,
    document: { documentElement } as unknown as Document,
    navigatorLanguages: ['en'],
    ...over
  })
  return { l10n, memory, storage, documentElement }
}

describe('the language of an app', () => {
  it('is English before anything is asked, with just English offered', () => {
    const { l10n } = app()
    expect(get(l10n.language)).toBe('en')
    expect(get(l10n.t)('a_one')).toBe('Back')
    expect(get(l10n.languages)).toEqual([{ code: 'en', name: 'English' }])
  })

  it('follows the browser\'s language when nothing is stored, per string, and sets <html lang dir>', async () => {
    const { l10n, documentElement } = app({ navigatorLanguages: ['fr-CA'] })
    await l10n.init()
    expect(get(l10n.languages).map((l) => l.code)).toEqual(['en', 'fr', 'nl'])
    expect(get(l10n.language)).toBe('fr')
    expect(get(l10n.t)('a_one')).toBe('Retour')
    expect(get(l10n.t)('a_three', { name: 'Ann' })).toBe('Hello Ann') // missing in the fr catalog: English
    expect(documentElement).toEqual({ lang: 'fr', dir: 'ltr' })
  })

  it('stays English for a browser language the server does not offer', async () => {
    const { l10n, documentElement } = app({ navigatorLanguages: ['de'] })
    await l10n.init()
    expect(get(l10n.language)).toBe('en')
    expect(documentElement.lang).toBe('en')
  })

  describe('a heart language the server resolves to its gateway (?related=1)', () => {
    const related = { bnm: { language: 'fr', messages: { a_one: 'Retour' } }, dz: { language: 'en', messages: {} } }
    const serve = (calls: string[], languages = LANGS) => fakeServer(languages, { fr: { a_one: 'Retour' }, nl: { a_one: 'Terug' } }, calls, related)

    it('asks once, with the flag, for the browser\'s first language when nothing offered matches, and shows the language that answered', async () => {
      const calls: string[] = []
      const { l10n, memory, documentElement } = app({ navigatorLanguages: ['bnm', 'de'], fetch: serve(calls) })
      await l10n.init()
      expect(calls.filter((c) => c.includes('/catalog/'))).toEqual(['http://api.test/l10n/web/catalog/bnm?related=1'])
      expect(get(l10n.language)).toBe('fr') // the language of the text, not the reader's own
      expect(get(l10n.t)('a_one')).toBe('Retour')
      expect(documentElement).toEqual({ lang: 'fr', dir: 'ltr' })
      expect(memory.size).toBe(0) // the browser's default is not a choice: nothing is stored
    })

    it('stays English when the server answers English for it, and makes no related request when the first language is English or matched', async () => {
      for (const [navigatorLanguages, asked] of [[['dz'], 1], [['en-GB', 'bnm'], 0], [['fr'], 0], [['nl-BE'], 0]] as const) {
        const calls: string[] = []
        const { l10n } = app({ navigatorLanguages: [...navigatorLanguages], fetch: serve(calls) })
        await l10n.init()
        expect(calls.filter((c) => c.includes('related=1')).length, navigatorLanguages.join()).toBe(asked)
        if (navigatorLanguages[0] === 'dz') expect(get(l10n.language)).toBe('en')
      }
    })

    it('makes no request at all when the server offers English alone (the approval switch `required`), and for Traditional Chinese', async () => {
      const calls: string[] = []
      const { l10n } = app({ navigatorLanguages: ['bnm'], fetch: serve(calls, [{ code: 'en', name: 'English' }]) })
      await l10n.init()
      expect(calls).toEqual(['http://api.test/l10n/web/languages'])
      expect(get(l10n.language)).toBe('en')
      const calls2: string[] = []
      const traditional = app({ navigatorLanguages: ['zh-TW'], fetch: serve(calls2) })
      await traditional.l10n.init()
      expect(calls2.filter((c) => c.includes('/catalog/'))).toEqual([])
      expect(get(traditional.l10n.language)).toBe('en')
    })

    it('a language the reader chose meanwhile is not overtaken by the related answer', async () => {
      const { l10n } = app({ navigatorLanguages: ['bnm'], fetch: serve([]) })
      const starting = l10n.init()
      await l10n.setLanguage('nl')
      await starting
      expect(get(l10n.language)).toBe('nl')
    })

    it('a stored choice and an offered browser language never ask for the flag', async () => {
      const calls: string[] = []
      const { l10n, memory } = app({ navigatorLanguages: ['bnm'], fetch: serve(calls) })
      memory.set(STORAGE_KEY, 'fr')
      await l10n.init()
      expect(calls.some((c) => c.includes('related'))).toBe(false)
      expect(get(l10n.language)).toBe('fr')
    })
  })

  it('prefers the stored choice, changes language without a reload and stores the new choice', async () => {
    const { l10n, memory, documentElement } = app({ navigatorLanguages: ['fr'] })
    memory.set(STORAGE_KEY, 'nl')
    await l10n.init()
    expect(get(l10n.t)('a_three', { name: 'Ann' })).toBe('Hallo Ann')
    let seen = ''
    const stop = l10n.t.subscribe((t) => (seen = t('a_one')))
    await l10n.setLanguage('fr')
    expect(seen).toBe('Retour') // the same subscription saw it: no new page
    expect(memory.get(STORAGE_KEY)).toBe('fr')
    expect(documentElement.lang).toBe('fr')
    await l10n.setLanguage('en')
    expect(seen).toBe('Back')
    expect(memory.get(STORAGE_KEY)).toBe('en')
    stop()
  })

  it('an explicit choice of English is kept over the browser\'s language', async () => {
    const { l10n, memory } = app({ navigatorLanguages: ['fr'] })
    memory.set(STORAGE_KEY, 'en')
    await l10n.init()
    expect(get(l10n.language)).toBe('en')
  })

  it('ignores a stored language the server no longer offers (the approval switch was turned back)', async () => {
    const { l10n, memory } = app({ navigatorLanguages: ['en'] })
    memory.set(STORAGE_KEY, 'hi')
    await l10n.init()
    expect(get(l10n.language)).toBe('en')
    expect(memory.get(STORAGE_KEY)).toBe('hi') // not erased: it applies again when the server offers it
  })

  it('is English when the server cannot be reached, and when it has nothing for the language', async () => {
    const down = (async () => {
      throw new Error('offline')
    }) as typeof fetch
    const { l10n } = app({ fetch: down, navigatorLanguages: ['fr'] })
    await l10n.init()
    expect(get(l10n.language)).toBe('en')
    expect(get(l10n.languages)).toEqual([{ code: 'en', name: 'English' }])
    const { l10n: b } = app({ fetch: fakeServer(LANGS, {}) })
    await b.setLanguage('fr')
    expect(get(b.language)).toBe('en')
  })

  it('a later choice wins over an earlier one that is still on its way', async () => {
    let release: () => void = () => {}
    const gate = new Promise<void>((r) => (release = r))
    const inner = fakeServer(LANGS, { fr: { a_one: 'Retour' }, nl: { a_one: 'Terug' } })
    const slowFr = (async (input: string | URL | Request) => {
      if (String(input).endsWith('/fr')) await gate
      return inner(input)
    }) as typeof fetch
    const { l10n } = app({ fetch: slowFr })
    const first = l10n.setLanguage('fr')
    await l10n.setLanguage('nl')
    release()
    await first
    expect(get(l10n.language)).toBe('nl')
    expect(get(l10n.t)('a_one')).toBe('Terug')
  })

  it('asks the API at the address it was given, once for the list and once for the stored language, in parallel', async () => {
    const calls: string[] = []
    const { l10n, memory } = app({ fetch: fakeServer(LANGS, { fr: { a_one: 'Retour' } }, calls) })
    memory.set(STORAGE_KEY, 'fr')
    await l10n.init()
    expect(calls.sort()).toEqual(['http://api.test/l10n/web/catalog/fr', 'http://api.test/l10n/web/languages'])
  })

  it('works with no storage and no document (server-side rendering, a blocked browser)', async () => {
    const { l10n } = app({ storage: null, document: null, navigatorLanguages: ['nl'] })
    await l10n.init()
    expect(get(l10n.t)('a_one')).toBe('Terug')
  })
})

describe('the search of the language picker', () => {
  const offered = [
    { code: 'en', name: 'English' },
    { code: 'es-419', name: 'Español (Latinoamérica)' },
    { code: 'fr', name: 'Français' },
    { code: 'hi', name: 'हिन्दी' },
    { code: 'id', name: 'Bahasa Indonesia' },
    { code: 'ne', name: 'नेपाली' },
    { code: 'nl', name: 'Nederlands' }
  ]
  const codes = (q: string) => filterLanguages(offered, q).map((l) => l.code)

  it('keeps every language, in the order offered, for an empty query', () => {
    expect(codes('')).toEqual(offered.map((l) => l.code))
    expect(codes('   ')).toEqual(offered.map((l) => l.code))
  })

  it('matches the own name, ignoring case and Latin accents', () => {
    expect(codes('fra')).toEqual(['fr'])
    expect(codes('FRANCAIS')).toEqual(['fr'])
    expect(codes('français')).toEqual(['fr'])
    expect(codes('espanol')).toEqual(['es-419'])
    expect(codes('latinoamerica')).toEqual(['es-419'])
    expect(codes('nederl')).toEqual(['nl'])
  })

  it('matches the code', () => {
    expect(codes('es-419')).toEqual(['es-419'])
    expect(codes('419')).toEqual(['es-419'])
    expect(codes('hi')).toEqual(['hi'])
    expect(codes('NL')).toEqual(['nl'])
  })

  it('matches the English name where the browser knows it', () => {
    expect(englishNameOf('fr')).toBe('French')
    expect(codes('french')).toEqual(['fr'])
    expect(codes('dutch')).toEqual(['nl'])
    expect(codes('nepali')).toEqual(['ne'])
    expect(filterLanguages([{ code: 'xx', name: 'Zzz' }], 'quux', () => 'Quux').map((l) => l.code)).toEqual(['xx'])
    expect(filterLanguages([{ code: 'xx', name: 'Zzz' }], 'quux', () => undefined)).toEqual([])
  })

  it('finds Chinese (Simplified) by Han characters, by the English name and by the code, and nothing else with them (pinyin and Traditional characters are not a way in)', () => {
    const list = [
      ...offered,
      { code: 'zh', name: '简体中文', english_name: 'Chinese (Simplified)' },
      { code: 'ja', name: '日本語', english_name: 'Japanese' }
    ]
    const found = (q: string) => filterLanguages(list, q).map((l) => l.code)
    for (const q of ['简体中文', '简体', '中文', '中', 'chinese', 'CHINESE', 'simplified', 'zh']) expect(found(q), q).toEqual(['zh'])
    expect(found('日本'), 'Han characters of another language do not find Chinese').toEqual(['ja'])
    expect(found('jiantizhongwen'), 'no pinyin').toEqual([])
    expect(found('簡體中文'), 'no Traditional characters').toEqual([])
    expect(found('繁體'), 'no Traditional name').toEqual([])
  })

  it("finds a language the browser has no name for by the English name the server sends (ilo, pmy, plt, tpi)", () => {
    const offered = [
      { code: 'ilo', name: 'Iloko', english_name: 'Ilocano' },
      { code: 'tpi', name: 'Tok Pisin', english_name: 'Tok Pisin' },
      { code: 'plt', name: 'Malagasy ôfisialy', english_name: 'Malagasy, Plateau' },
      { code: 'pmy', name: 'Papuan Malay', english_name: 'Papuan Malay' } // CLDR has no name for this one at all: the code is all the browser can show
    ]
    expect(filterLanguages(offered, 'ilocano').map((l) => l.code)).toEqual(['ilo'])
    expect(filterLanguages(offered, 'plateau').map((l) => l.code)).toEqual(['plt'])
    expect(filterLanguages(offered, 'malagasy').map((l) => l.code)).toEqual(['plt'])
    expect(filterLanguages(offered, 'papuan').map((l) => l.code)).toEqual(['pmy'])
    expect(filterLanguages(offered, 'ILOKO').map((l) => l.code)).toEqual(['ilo'])
    expect(filterLanguages(offered, 'tpi').map((l) => l.code)).toEqual(['tpi'])
    expect(filterLanguages([{ code: 'ilo', name: 'Iloko' }], 'ilocano')).toEqual([]) // the browser's name for it is "Iloko": without the server's English name "Ilocano" finds nothing
  })

  it('matches a query in the script of the language, vowel signs included', () => {
    expect(codes('हिन्दी')).toEqual(['hi'])
    expect(codes('हिन')).toEqual(['hi'])
    expect(codes('नेपा')).toEqual(['ne'])
    expect(codes('हन')).toEqual([]) // the vowel sign is part of the word
  })

  it('puts those that start with the query before those that only contain it, and finds nothing for nonsense', () => {
    // "n" starts nl, ne (name or code) and en? no: "English" has an n inside, "Indonesia", "Bahasa Indonesia" too
    const order = codes('n')
    expect(order.slice(0, 2).sort()).toEqual(['ne', 'nl'])
    expect(order).toContain('en')
    expect(codes('zzzz')).toEqual([])
  })

  it('folds like a person reads', () => {
    expect(fold('  ÉCOLE ')).toBe('ecole')
    expect(fold('हिन्दी')).toBe('हिन्दी')
  })

  it('folds the Arabic script: marks, tatweel, the forms of yeh, kaf, heh and alef, and the digits, so the same word typed on another keyboard is found', () => {
    expect(fold('اُردُو')).toBe(fold('اردو')) // the API's national name of Urdu has every vowel mark
    expect(fold('فارسی')).toBe(fold('فارسي')) // Persian yeh against Arabic yeh
    expect(fold('کتاب')).toBe(fold('كتاب')) // Persian kaf against Arabic kaf
    expect(fold('العربية')).toBe(fold('العربيه')) // teh marbuta typed as heh
    expect(fold('الْعَرَبِيَّةُ')).toBe(fold('العربية')) // the vowel marks and the shadda
    expect(fold('الـعـربية')).toBe(fold('العربية')) // tatweel
    expect(fold('می\u200cشود')).toBe(fold('میشود')) // the half-space (ZWNJ) of Persian: typed with or without it, the same word
    expect(fold('زبان\u200cها')).toBe(fold('زبانها'))
    expect(fold('أحمد')).toBe(fold('احمد')) // alef with hamza, and with maddah or hamza below:
    expect(fold('آب')).toBe(fold('اب'))
    expect(fold('إسلام')).toBe(fold('اسلام'))
    expect(fold('ہند')).toBe(fold('هند')) // Urdu heh
    expect(fold('١٢٣')).toBe('123') // Arabic-Indic digits
    expect(fold('۱۲۳')).toBe('123') // Persian and Urdu digits
    expect(fold('اردو')).not.toBe(fold('فارسی')) // different words stay different
    expect(fold('हिन्दी')).toBe('हिन्दी') // the other scripts are not touched
  })

  it('finds the Arabic-script languages by a name typed with or without marks, with either yeh or kaf, and by the English name and the code', () => {
    const list = [
      { code: 'en', name: 'English' },
      { code: 'arb', name: 'العربية', english_name: 'Arabic (Standard)' },
      { code: 'fa', name: 'فارسی', english_name: 'Persian (Farsi)' },
      { code: 'ur', name: 'اردو', english_name: 'Urdu' },
      { code: 'ur-deva', name: 'उर्दू', english_name: 'Urdu (Devanagari script)' }
    ]
    const found = (q: string) => filterLanguages(list, q, () => undefined).map((l) => l.code)
    expect(found('اُردُو')).toEqual(['ur']) // the name with its marks
    expect(found('اردو')).toEqual(['ur'])
    expect(found('فارسي')).toEqual(['fa']) // an Arabic keyboard
    expect(found('فارسی')).toEqual(['fa'])
    expect(found('العربيه')).toEqual(['arb'])
    expect(found('عربي')).toEqual(['arb'])
    expect(found('standard')).toEqual(['arb'])
    expect(found('farsi')).toEqual(['fa'])
    expect(found('urdu')).toEqual(['ur', 'ur-deva']) // both Urdus: the Devanagari one by its English name
    expect(found('ur')).toEqual(['ur', 'ur-deva'])
    expect(found('उर्दू')).toEqual(['ur-deva'])
  })
})

describe('isolates around a placeholder (decision G8: a right-to-left draft may write <U+2068>{label}<U+2069> so a number or a name from the data cannot reorder the sentence)', () => {
  const FSI = '\u2068'
  const PDI = '\u2069'
  it('are text for the formatter: the value is put between them, the placeholder name is still found, plurals inside are unharmed', () => {
    const messages = { a: `${FSI}{label}${PDI}: ${FSI}{count}${PDI}`, b: `${FSI}{count, plural, =0 {لا شيء} one {#} other {#}}${PDI}` }
    const t = translator({ a: '{label}: {count}', b: '{count, plural, =0 {none} one {#} other {#}}' }, messages, 'arb')
    expect(t('a', { label: 'DOC', count: 3 })).toBe(`${FSI}DOC${PDI}: ${FSI}3${PDI}`)
    expect(t('b', { count: 0 })).toBe(`${FSI}لا شيء${PDI}`)
    // a message the formatter could not fill falls back to English, as for any other message: the isolates did not change the placeholder set
    expect(translator({ a: '{label}: {count}' }, { a: `${FSI}{lable}${PDI}` }, 'arb')('a', { label: 'x', count: 1 })).toBe('x: 1')
  })
})
