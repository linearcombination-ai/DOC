// The language of one web app: stores for `t`, the language and the offered languages, a language change that does not reload the page, the stored choice and
// `<html lang dir>`. The app creates one in its own `src/lib/l10n.ts` from its English catalogs; the kit holds no global state (so DOC's own frontend can create its own).
//
// Where the text comes from: English is compiled into the page (the first paint and the fallback of every string are English, exactly as before). When the reader's
// language is not English the page asks the API for it (`GET {apiBase}/l10n/web/languages`, `GET {apiBase}/l10n/web/catalog/{lang}`); the server answers only what it
// may show under the approval switch of the platform (DOC_L10N_APPROVAL), so a draft reaches a browser only when the switch is `draft`. The browser's HTTP cache
// revalidates the catalog by its ETag; nothing is kept in localStorage but the choice itself.
import { derived, writable } from 'svelte/store'
import type { Readable } from 'svelte/store'
import { directionOf, isTraditionalChinese, matchLanguage, readStored, translator, writeStored } from './messages'
import type { Catalog, Translate } from './messages'

/** A language the server offers: its own name, and its English name when the server has it (the browser's own data has none for some languages: Ilocano, Tok Pisin). */
export type WebLanguage = { code: string; name: string; english_name?: string }
export type LanguageList = { approval: string; languages: WebLanguage[] }
/** What the catalog route answers. With `?related=1` (asked of a server that runs the draft switch) the answer also says `step`: how the language that answered was reached
 * (`exact`, `parent`, `gateway` when the heart language reads its gateway's words, `english`). */
export type ServedCatalog = { requested: string; language: string; approval: string; version: string; messages: Catalog; step?: string }

export type L10nOptions<Id extends string> = {
  /** Every English message of the app's areas (the merge of the area files `catalog/web/<area>/en.json`). */
  english: Record<Id, string>
  /** The API's address, as the app's other calls use it (`PUBLIC_BACKEND_API_URL`). */
  apiBase: string
  /** For tests. */
  fetch?: typeof fetch
  storage?: Storage | null
  document?: Pick<Document, 'documentElement'> | null
  navigatorLanguages?: readonly string[]
}

export type L10n<Id extends string> = {
  /** `$t('id', { name: value })`: the sentence in the reader's language, English for every string the language lacks. */
  t: Readable<Translate<Id>>
  /** The language the page is in now (`en` until a catalog has arrived). */
  language: Readable<string>
  direction: Readable<'ltr' | 'rtl'>
  /** The languages the server offers now, English first; just English until `init` has heard from the server (or when the server cannot be reached). */
  languages: Readable<WebLanguage[]>
  /** Choose a language (the picker): no reload, stored for the next visit. `en` goes back to English. */
  setLanguage: (code: string) => Promise<void>
  /** In the browser, once, when the app has started: ask the server which languages it offers, then use the stored choice, else the browser's language, else English. */
  init: () => Promise<void>
}

const ENGLISH: WebLanguage = { code: 'en', name: 'English' }

export function createL10n<Id extends string>(options: L10nOptions<Id>): L10n<Id> {
  const doFetch = options.fetch ?? (typeof fetch === 'function' ? fetch.bind(globalThis) : undefined)
  const storage = options.storage !== undefined ? options.storage : browserStorage()
  const doc = options.document !== undefined ? options.document : typeof document === 'undefined' ? null : document
  const base = options.apiBase.replace(/\/+$/, '')

  const language = writable('en')
  const served = writable<Catalog | null>(null)
  const languages = writable<WebLanguage[]>([ENGLISH])
  const t = derived([language, served], ([$language, $served]) => translator(options.english, $served, $language))
  const direction = derived(language, ($language) => directionOf($language))
  let latest = 0

  function apply(code: string, messages: Catalog | null) {
    language.set(code)
    served.set(messages)
    if (doc) {
      doc.documentElement.lang = code
      doc.documentElement.dir = directionOf(code)
    }
  }

  async function getJson<T>(path: string): Promise<T | null> {
    if (!doFetch) return null
    try {
      const response = await doFetch(`${base}${path}`)
      return response.ok ? ((await response.json()) as T) : null
    } catch {
      return null
    }
  }

  const catalogOf = (code: string, related = false) => getJson<ServedCatalog>(`/l10n/web/catalog/${encodeURIComponent(code)}${related ? '?related=1' : ''}`)

  async function choose(code: string, pending?: Promise<ServedCatalog | null>) {
    const mine = ++latest
    if (code === 'en') {
      apply('en', null)
      return
    }
    const answer = await (pending ?? catalogOf(code))
    if (mine !== latest) return // a later choice has overtaken this one
    if (answer && answer.language !== 'en' && Object.keys(answer.messages).length > 0) apply(code, answer.messages)
    else apply('en', null) // the server has nothing to show in this language now (the switch was turned back, or the server is out of reach): English, as always
  }

  return {
    t,
    language,
    direction,
    languages,
    async setLanguage(code: string) {
      writeStored(storage, code)
      await choose(code)
    },
    async init() {
      const began = latest // a choice the reader makes while init is still asking is theirs, and is not overtaken by the browser's default
      const stored = readStored(storage)
      // the stored language's catalog is asked for while the list is on its way: one round trip, not two (it is used only if the list offers the language)
      const early = stored && stored !== 'en' ? catalogOf(stored) : undefined
      const list = await getJson<LanguageList>('/l10n/web/languages')
      const offered = list?.languages?.length ? list.languages : [ENGLISH]
      languages.set(offered)
      const codes = offered.map((l) => l.code)
      if (stored && codes.includes(stored)) return choose(stored, early)
      if (stored === 'en') return choose('en')
      const preferred = options.navigatorLanguages ?? (typeof navigator === 'undefined' ? [] : navigator.languages ?? [])
      const matched = matchLanguage(preferred, codes)
      if (matched) return choose(matched)
      // Nothing offered matches the browser's languages. The reader may speak a heart language whose gateway the server has words for (Batanga reads French): ask once, with the
      // `related` flag, for the browser's first language, and let the server resolve it. Only when the server offers more than English (under `required` it offers English alone:
      // no request, English), and never for a reader whose first language is English or Traditional Chinese.
      const first = preferred[0]
      if (first && codes.length > 1 && first.toLowerCase().split(/[-_]/)[0] !== 'en' && !isTraditionalChinese(first)) {
        if (latest !== began) return
        const answer = await catalogOf(first, true)
        if (latest !== began) return // the reader chose a language meanwhile
        ++latest
        if (answer && answer.language !== 'en' && Object.keys(answer.messages).length > 0) return apply(answer.language, answer.messages)
      }
      return choose('en')
    }
  }
}

function browserStorage(): Storage | null {
  try {
    return typeof localStorage === 'undefined' ? null : localStorage
  } catch {
    return null // reading `localStorage` itself throws when storage is blocked
  }
}
