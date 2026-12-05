// The search of the language picker: pure, so it is tested without a browser (`l10n.test.ts`).
// A language matches a query when the query is inside its own name ("Français"), its English name ("French": the server's `english_name`, else the browser's own data, which has
// none for a few languages such as Ilocano), or its code ("fr", "es-419"),
// ignoring case and the accents of Latin letters ("francais" finds "Français"). Only the Latin combining marks (U+0300 to U+036F) are dropped: the vowel signs of
// Devanagari and other scripts are letters of the word, so a query in the script stays exact.
import type { WebLanguage } from './createL10n'

export function fold(text: string): string {
  return text
    .normalize('NFD')
    .replace(/[̀-ͯ]/g, '')
    .normalize('NFC')
    .toLocaleLowerCase()
    .trim()
}

/** The English name of a language code ("fr" is "French"), from the browser's own data; `undefined` where the browser has none. */
export function englishNameOf(code: string): string | undefined {
  try {
    const name = new Intl.DisplayNames(['en'], { type: 'language' }).of(code)
    return name && name !== code ? name : undefined
  } catch {
    return undefined
  }
}

/** The languages that match the query, in the order offered, those that start with it (in any of the three) first. An empty query keeps them all. */
export function filterLanguages(languages: readonly WebLanguage[], query: string, englishName: (code: string) => string | undefined = englishNameOf): WebLanguage[] {
  const q = fold(query)
  if (!q) return [...languages]
  const hits: { language: WebLanguage; rank: number }[] = []
  for (const language of languages) {
    const fields = [language.name, language.english_name, englishName(language.code), language.code].filter((f): f is string => !!f).map(fold)
    if (fields.some((f) => f.startsWith(q))) hits.push({ language, rank: 0 })
    else if (fields.some((f) => f.includes(q))) hits.push({ language, rank: 1 })
  }
  return hits.sort((a, b) => a.rank - b.rank).map((h) => h.language) // Array.prototype.sort is stable
}
