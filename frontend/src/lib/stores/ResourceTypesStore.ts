import { writable } from 'svelte/store'
import type { Writable } from 'svelte/store'
import { DEFAULT_TW_MODE } from '$lib/twMode'
import type { TwMode } from '$lib/twMode'

export let resourceTypesStore: Writable<Array<string>> = writable<Array<string>>([])
export let lang0ResourceTypesStore: Writable<Array<string>> = writable<Array<string>>([])
export let lang1ResourceTypesStore: Writable<Array<string>> = writable<Array<string>>([])
export let resourceTypesCountStore: Writable<number> = writable<number>(0)
export let usfmAvailableStore: Writable<boolean> = writable<boolean>(false)
// How the Translation Words definitions are offered ('link' unless the user chooses to include them); kept like every other setting.
export let twModeStore: Writable<TwMode> = writable<TwMode>(DEFAULT_TW_MODE)
export let twResourceRequestedStore: Writable<boolean> = writable<boolean>(false)
