import { derived } from 'svelte/store'
import { createNoBible } from '$kit/noBible'
import { lang0CodeAndNameStore, lang1CodeAndNameStore } from '$lib/stet/stores/LanguagesStore'

// The early warning is the kit's (`$kit/noBible`, shared with Passages); STET gives it its route and the two languages the person has chosen.
const noBible = createNoBible(
  '/stet/languages_without_bible',
  derived([lang0CodeAndNameStore, lang1CodeAndNameStore], ([source, target]) => [source, target])
)

/** The codes of the languages the catalog lists with no Bible text (empty until the API has answered, and when it cannot: then no warning is shown). */
export const noBibleLanguagesStore = noBible.withoutBible

/** The selected languages that have no Bible text: `[code, name]`. */
export const languagesLackingBibleStore = noBible.lacking

/** Ask the API once per page load. */
export const loadNoBibleLanguages = noBible.load
