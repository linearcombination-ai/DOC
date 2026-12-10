import { createNoBible } from '$kit/noBible'
import { languagesClickedOrderStore } from '$lib/passages/stores/LanguagesStore'

// The early warning is the kit's (`$kit/noBible`, shared with STET); Passages gives it its route and the languages the person has chosen (`"code, name"`, in the order of the choice).
const noBible = createNoBible('/passages/languages_without_bible', languagesClickedOrderStore)

/** The codes of the languages the catalog lists with no Bible text (empty until the API has answered, and when it cannot: then no warning is shown). */
export const noBibleLanguagesStore = noBible.withoutBible

/** The selected languages that have no Bible text: `[code, name]`. */
export const languagesLackingBibleStore = noBible.lacking

/** Ask the API once per page load. */
export const loadNoBibleLanguages = noBible.load
