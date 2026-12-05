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

const RTL_LANGUAGES = new Set(['ar', 'arc', 'ckb', 'dv', 'fa', 'he', 'ks', 'ku', 'ps', 'sd', 'ug', 'ur', 'yi'])
const RTL_SCRIPTS = new Set(['arab', 'hebr', 'thaa', 'syrc', 'adlm', 'nkoo', 'rohg'])

/** `ltr` or `rtl` for a language tag: the script subtag decides when there is one, else the language. All six test languages are left to right. */
export function directionOf(tag: string): 'ltr' | 'rtl' {
  const parts = tag.toLowerCase().replace(/_/g, '-').split('-')
  const script = parts.slice(1).find((p) => p.length === 4)
  if (script) return RTL_SCRIPTS.has(script) ? 'rtl' : 'ltr'
  return RTL_LANGUAGES.has(parts[0] ?? '') ? 'rtl' : 'ltr'
}

/**
 * The first of the reader's languages (the browser's `navigator.languages`, in order) that an offered language answers: the full tag, then the language alone,
 * then any offered tag of the same language (`es-MX` is answered by `es-419`). `null` when none does: English.
 */
export function matchLanguage(preferred: readonly string[], available: readonly string[]): string | null {
  const lower = new Map(available.map((a) => [a.toLowerCase(), a]))
  for (const wanted of preferred) {
    const tag = wanted.toLowerCase().replace(/_/g, '-')
    const primary = tag.split('-')[0] ?? ''
    const answer = lower.get(tag) ?? lower.get(primary) ?? available.find((a) => a.toLowerCase().split('-')[0] === primary)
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
