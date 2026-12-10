// The early warning for a language that has no Bible text in the catalog, one implementation for the STET and Passages pages (the captain's rule: what the apps share is written
// once, in the kit). The API lists those languages once (`GET /stet/languages_without_bible`, `GET /passages/languages_without_bible`: the same function answers both, from the
// catalog, no clone); the page keeps the list and checks a selection against it, so a person learns when they choose the language and not after waiting. Each app gives the kit
// the path of its route and the store of what is selected; the rest (the fetch, the check, the once-per-load ask, the stores) is here. No Svelte component, no `$app` import.
import { derived, writable } from 'svelte/store'
import type { Readable, Writable } from 'svelte/store'

/** The selected languages (`"code, name"` as the language lists carry them) that are in the list of languages without a Bible, as `[code, name]`. */
export function lackingBible(selected: Array<string | null | undefined>, withoutBible: string[]): Array<[string, string]> {
  const out: Array<[string, string]> = []
  for (const entry of selected) {
    if (!entry) continue
    const at = entry.indexOf(', ')
    const code = at < 0 ? entry : entry.slice(0, at)
    const name = at < 0 ? entry : entry.slice(at + 2)
    if (withoutBible.includes(code) && !out.some(([c]) => c === code)) out.push([code, name])
  }
  return out
}

/**
 * GET `<path>` (`/stet/languages_without_bible` or `/passages/languages_without_bible`): the codes of the languages the catalog lists with no Bible text. Not in the contract
 * documents (a plain `{"lang_codes": [...]}`, which the page reads once), so it is typed here.
 */
export async function getLanguagesWithoutBible(apiRootUrl: string, path: string): Promise<string[]> {
  const response = await fetch(`${apiRootUrl}${path}`)
  if (!response.ok) throw new Error(response.statusText)
  const body = (await response.json()) as { lang_codes?: unknown }
  return Array.isArray(body.lang_codes) ? body.lang_codes.filter((c): c is string => typeof c === 'string') : []
}

export type NoBible = {
  /** The codes of the languages the catalog lists with no Bible text (empty until the API has answered, and when it cannot: then no warning is shown). */
  withoutBible: Writable<string[]>
  /** The selected languages that have no Bible text: `[code, name]`. */
  lacking: Readable<Array<[string, string]>>
  /** Ask the API once per page load (a failed answer is asked again the next time a page needs it). */
  load: (apiRootUrl: string) => Promise<void>
}

/** The stores of one app: `path` is its route, `selected` the languages the person has chosen (`"code, name"`). */
export function createNoBible(path: string, selected: Readable<Array<string | null | undefined>>): NoBible {
  const withoutBible: Writable<string[]> = writable([])
  let asked = false
  return {
    withoutBible,
    lacking: derived([selected, withoutBible], ([chosen, list]) => lackingBible(chosen, list)),
    async load(apiRootUrl: string): Promise<void> {
      if (asked) return
      asked = true
      try {
        withoutBible.set(await getLanguagesWithoutBible(apiRootUrl, path))
      } catch (err) {
        asked = false
        console.error(err)
      }
    }
  }
}
