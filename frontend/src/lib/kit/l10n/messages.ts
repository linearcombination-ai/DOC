// The message reader of the web pages (stage 4 of the localization plan, docs/L10N.md): pure functions, no Svelte, no browser, no network.
//
// A catalog is the flat JSON object the Rust crate doc-l10n reads (snake_case ids to ICU MessageFormat sources). English is compiled into the page; another language's
// messages are what the API serves (`GET /l10n/web/catalog/<lang>`: only text the server may show, see docs/L10N.md) and may be missing for any id. The rule is
// per string, as in Sefer: the message of the language if there is one and it formats, else English, else (a bug the build's checks make impossible) the id itself.
import { IntlMessageFormat } from 'intl-messageformat'

export type Catalog = Record<string, string>
export type Values = Record<string, string | number>
export type Translate<Id extends string> = (id: Id, values?: Values) => string

/** A tag Intl accepts, else English: a bad tag from storage or from the server must never throw while a page renders. */
export function safeLocale(tag: string): string {
  try {
    return Intl.getCanonicalLocales(tag)[0] ?? 'en'
  } catch {
    return 'en'
  }
}

const formatters = new Map<string, IntlMessageFormat | null>()

/** The sentence of one ICU message for a locale (plural rules and `#` follow the locale); `null` when the source does not parse or does not format. */
export function formatMessage(source: string, locale: string, values?: Values): string | null {
  const key = `${locale}\u0000${source}`
  let f = formatters.get(key)
  if (f === undefined) {
    try {
      f = new IntlMessageFormat(source, locale)
    } catch {
      f = null
    }
    formatters.set(key, f)
  }
  if (f === null) return null
  try {
    return String(f.format(values ?? {}))
  } catch {
    return null
  }
}

/**
 * The translator of one language: `t(id, values)`.
 * `served` is what the API gave for the language (a message that is not English, by id), `null` for English alone.
 */
export function translator<Id extends string>(english: Record<Id, string>, served: Catalog | null, language: string): Translate<Id> {
  const locale = safeLocale(language)
  return (id, values) => {
    const own = served?.[id]
    if (own !== undefined) {
      const text = formatMessage(own, locale, values)
      if (text !== null) return text
    }
    const fallback = english[id]
    if (fallback === undefined) return id
    return formatMessage(fallback, 'en', values) ?? id
  }
}

// ---------------------------------------------------------------- which language, which direction

/**
 * Languages written right to left. The ISO 639-3 codes of Arabic-script languages are listed too (`arb` is the code the language API and our gateway set use for Standard
 * Arabic; `pes`, `prs`, `pbt`, `pnb`, `apd`, `ary`, `arz` are the Persian, Dari, Pashto, Punjabi (Shahmukhi) and Arabic-variety codes of the API): they are three letters,
 * so only this set, never a script subtag, tells them apart from a left-to-right language. A tag with a script subtag (`ur-Deva`) is decided by the script, not by this set.
 */
const RTL_LANGUAGES = new Set([
  'ar', 'arb', 'arc', 'apd', 'ary', 'arz', 'ckb', 'dv', 'fa', 'he', 'ks', 'ku', 'pbt', 'pes', 'pnb', 'prs', 'ps', 'sd', 'ug', 'ur', 'yi'
])
const RTL_SCRIPTS = new Set(['arab', 'hebr', 'thaa', 'syrc', 'adlm', 'nkoo', 'rohg'])

/** `ltr` or `rtl` for a language tag: the script subtag decides when there is one, else the language. */
export function directionOf(tag: string): 'ltr' | 'rtl' {
  const parts = tag.toLowerCase().replace(/_/g, '-').split('-')
  const script = parts.slice(1).find((p) => p.length === 4)
  if (script) return RTL_SCRIPTS.has(script) ? 'rtl' : 'ltr'
  return RTL_LANGUAGES.has(parts[0] ?? '') ? 'rtl' : 'ltr'
}

/**
 * The browser's tags that name a language by another code than ours (captain, gateway-language round): the browser says `fil`, `ar`, `pt` and `zh-CN`, our codes are `tl`,
 * `arb`, `pt-br` and `zh`. Keys are lower case; a regional tag (`ar-EG`, `pt-PT`) is looked up by its full tag and then by its language. **No Traditional Chinese:** `zh-TW`,
 * `zh-HK`, `zh-MO` and any `zh-Hant` are not answered by `zh` (the API has Simplified only), see `isTraditionalChinese`. `es-ES` and `es-MX` need no entry here: any
 * offered tag of the same language answers them (`es-419`).
 */
export const BROWSER_ALIASES: Readonly<Record<string, string>> = {
  fil: 'tl',
  ar: 'arb',
  pt: 'pt-br',
  zh: 'zh',
  'zh-cn': 'zh',
  'zh-sg': 'zh',
  'zh-hans': 'zh'
}

/** `zh-TW`, `zh-HK`, `zh-MO` and every `zh-Hant...`: the reader of Traditional Chinese, whom a Simplified text must not silently answer. */
export function isTraditionalChinese(tag: string): boolean {
  const parts = tag.toLowerCase().replace(/_/g, '-').split('-')
  return parts[0] === 'zh' && (parts.includes('hant') || parts.some((p) => p === 'tw' || p === 'hk' || p === 'mo'))
}

/**
 * The first of the reader's languages (the browser's `navigator.languages`, in order) that an offered language answers: the full tag, then the language alone,
 * then any offered tag of the same language (`es-MX` is answered by `es-419`), each also through `BROWSER_ALIASES` (`fil` by `tl`, `ar-EG` by `arb`, `pt-BR` by `pt-br`,
 * `zh-CN` by `zh`). `null` when none does: English. A Traditional Chinese tag is skipped, never answered by `zh`.
 */
export function matchLanguage(preferred: readonly string[], available: readonly string[]): string | null {
  const lower = new Map(available.map((a) => [a.toLowerCase(), a]))
  const primaryOf = (tag: string) => tag.toLowerCase().split('-')[0] ?? ''
  for (const wanted of preferred) {
    const tag = wanted.toLowerCase().replace(/_/g, '-')
    const primary = primaryOf(tag)
    if (isTraditionalChinese(tag)) continue
    const keys = [tag, BROWSER_ALIASES[tag], primary, BROWSER_ALIASES[primary]].filter((k): k is string => !!k)
    let answer: string | undefined = keys.map((k) => lower.get(k)).find((a) => a !== undefined)
    answer ??= available.find((a) => primaryOf(a) === primary)
    const aliasedPrimary = BROWSER_ALIASES[primary]
    if (!answer && aliasedPrimary) answer = available.find((a) => primaryOf(a) === primaryOf(aliasedPrimary))
    if (answer && answer.toLowerCase() !== 'en') return answer
    if (primary === 'en') return null // English is the reader's first choice: stay English, do not look at the next language
  }
  return null
}

// ---------------------------------------------------------------- the stored choice

export const STORAGE_KEY = 'doc.interface_language'

/** The language the reader chose before (`null` when none, or when storage is blocked). Never throws. */
export function readStored(storage: Pick<Storage, 'getItem'> | null | undefined): string | null {
  try {
    return storage?.getItem(STORAGE_KEY) ?? null
  } catch {
    return null
  }
}

export function writeStored(storage: Pick<Storage, 'setItem'> | null | undefined, code: string): void {
  try {
    storage?.setItem(STORAGE_KEY, code)
  } catch {
    /* private mode or storage blocked: the choice lasts until the page closes */
  }
}
