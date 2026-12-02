import { writable } from 'svelte/store'
import type { Writable } from 'svelte/store'

// DOC's LanguageSearch (copied unchanged) shows a count badge from DOC's own language count store. The Passages pages keep their count in
// $lib/passages/stores/LanguagesStore and never write DOC's, so in DOC the badge never appears on the Passages pages. This store is that same,
// never-written value: the pages look and behave as they do in DOC.
export const langCountStore: Writable<number> = writable<number>(0)
