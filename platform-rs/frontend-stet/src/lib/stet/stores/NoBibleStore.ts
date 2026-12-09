import { derived, writable } from 'svelte/store'
import type { Readable, Writable } from 'svelte/store'
import { getLanguagesWithoutBible } from '$lib/api/api'
import { lackingBible } from '$lib/stet/noBible'
import { lang0CodeAndNameStore, lang1CodeAndNameStore } from '$lib/stet/stores/LanguagesStore'

/** The codes of the languages the catalog lists with no Bible text (empty until the API has answered, and when it cannot: then no warning is shown). */
export const noBibleLanguagesStore: Writable<string[]> = writable([])

let asked = false

/** Ask the API once per page load (a failed answer is asked again the next time a page needs it). */
export async function loadNoBibleLanguages(apiRootUrl: string): Promise<void> {
  if (asked) return
  asked = true
  try {
    noBibleLanguagesStore.set(await getLanguagesWithoutBible(apiRootUrl))
  } catch (err) {
    asked = false
    console.error(err)
  }
}

/** The selected languages that have no Bible text: `[code, name]`. */
export const languagesLackingBibleStore: Readable<Array<[string, string]>> = derived(
  [lang0CodeAndNameStore, lang1CodeAndNameStore, noBibleLanguagesStore],
  ([source, target, withoutBible]) => lackingBible([source, target], withoutBible)
)
