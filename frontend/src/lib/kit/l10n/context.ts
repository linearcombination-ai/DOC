// How the kit's own components (Back, Next, Close, the loading text) get their words: from the app that mounted them, through Svelte's context, so the kit holds no
// store of its own. The app's root layout calls `setL10n(l10n)` once; a component calls `getT()`. With no app above it (a test, a story) it reads English.
import { getContext, setContext } from 'svelte'
import { readable } from 'svelte/store'
import type { Readable } from 'svelte/store'
import common from '$catalog/common/en.json'
import { translator } from './messages'
import type { Translate } from './messages'

/** The ids of the words the kit's components use: every message of the `common` area (the words the apps share, the findings note among them). */
export type KitId = keyof typeof common & string

const KEY = Symbol('doc-l10n')
const english = readable<Translate<KitId>>(translator(common as Record<KitId, string>, null, 'en'))

export function setL10n(l10n: { t: Readable<Translate<KitId>> }): void {
  setContext(KEY, l10n.t)
}

export function getT(): Readable<Translate<KitId>> {
  return getContext<Readable<Translate<KitId>> | undefined>(KEY) ?? english
}
