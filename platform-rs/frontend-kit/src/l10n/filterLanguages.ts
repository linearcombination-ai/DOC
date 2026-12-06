// The search of the language picker: pure, so it is tested without a browser (`l10n.test.ts`).
// A language matches a query when the query is inside its own name ("Français"), its English name ("French": the server's `english_name`, else the browser's own data, which has
// none for a few languages such as Ilocano), or its code ("fr", "es-419"),
// ignoring case and the accents of Latin letters ("francais" finds "Français"). Only the Latin combining marks (U+0300 to U+036F) are dropped: the vowel signs of
// Devanagari and other scripts are letters of the word, so a query in the script stays exact. The Arabic script is folded too, because the same word is typed with different keys:
// the vowel marks (harakat, U+064B to U+065F and U+0670), the tatweel (U+0640), the Quranic marks and the half-space (the zero width non-joiner, U+200C, which Persian writes inside a word: a name or a query with it and without it is the same) are dropped, the Arabic, Persian and Urdu forms of yeh (ي ى ی), kaf (ك ک),
// heh (ه ة ہ ھ ۃ) and the alef with a mark (أ إ آ ٱ) are one letter, and the Arabic-Indic and Persian digits are 0 to 9, so `اردو` finds the API's `اُردُو` and `فارسي` finds `فارسی`.
import type { WebLanguage } from './createL10n'

const ARABIC_MARKS = /[\u064B-\u065F\u0670\u0640\u06D6-\u06ED\u200C]/g // harakat, superscript alef, tatweel, Quranic marks, the half-space (ZWNJ, U+200C: Persian writes it inside a word, a query is typed without it)
// one letter for the forms of the same letter: yeh, kaf, heh, alef wasla (a letter with a hamza or maddah mark decomposes to its base letter and a mark that is dropped above)
const ARABIC_LETTERS: Readonly<Record<string, string>> = {
  '\u0649': '\u064A', // alef maksura ى
  '\u06CC': '\u064A', // Persian and Urdu yeh ی
  '\u06D0': '\u064A', // yeh with a small v ې
  '\u06D2': '\u064A', // Urdu yeh barree ے
  '\u06A9': '\u0643', // Persian and Urdu kaf ک
  '\u06AA': '\u0643', // Sindhi kaf ڪ
  '\u0629': '\u0647', // teh marbuta ة
  '\u06C1': '\u0647', // Urdu heh goal ہ
  '\u06BE': '\u0647', // Urdu heh doachashmee ھ
  '\u06C3': '\u0647', // teh marbuta goal ۃ
  '\u06C0': '\u0647', // heh with yeh above ۀ
  '\u0671': '\u0627' // alef wasla ٱ
}
const ARABIC_LETTER = /[\u0649\u06CC\u06D0\u06D2\u06A9\u06AA\u0629\u06C1\u06BE\u06C3\u06C0\u0671]/g

export function fold(text: string): string {
  return text
    .normalize('NFD')
    .replace(/[\u0300-\u036F]/g, '')
    .replace(ARABIC_MARKS, '')
    .replace(ARABIC_LETTER, (c) => ARABIC_LETTERS[c] ?? c)
    .replace(/[\u0660-\u0669]/g, (d) => String(d.charCodeAt(0) - 0x660)) // Arabic-Indic digits
    .replace(/[\u06F0-\u06F9]/g, (d) => String(d.charCodeAt(0) - 0x6f0)) // Persian and Urdu digits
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
