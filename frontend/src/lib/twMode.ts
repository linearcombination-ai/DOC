// How the Translation Words definitions are offered in the document: the request's `tw_mode`. Nothing here imports Svelte, a store or the environment, so a unit test can
// read all of it.

/** The values the API takes (`link` is what it does when the field is not sent). */
export type TwMode = 'link' | 'include_used' | 'include'

/** The default: the words link to the definitions online and no definitions are included. */
export const DEFAULT_TW_MODE: TwMode = 'link'

/**
 * The three choices, in the order the page shows them, with the web catalog messages of each: the ids are written out (not built from the value) so that the catalog test
 * that finds the ids the pages use sees them.
 */
export const TW_MODE_CHOICES = [
  { value: 'link', label: 'doc_tw_mode_link', help: 'doc_tw_mode_link_help' },
  { value: 'include_used', label: 'doc_tw_mode_used', help: 'doc_tw_mode_used_help' },
  { value: 'include', label: 'doc_tw_mode_all', help: 'doc_tw_mode_all_help' }
] as const

/**
 * The `tw_mode` the request carries: the choice when Translation Words is among the chosen resource types, else `link` (a choice made before the words were taken out of the
 * basket again does not travel with a request that has no words).
 */
export function twModeForRequest(twRequested: boolean, chosen: TwMode): TwMode {
  return twRequested ? chosen : DEFAULT_TW_MODE
}
