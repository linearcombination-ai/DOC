import { writable } from 'svelte/store';
import type { Writable } from 'svelte/store';
import type { Failure } from '$kit/failures';

export let documentReadyStore: Writable<boolean> = writable(false);
export let errorStore: Writable<string | null> = writable(null);
/** Why the last document failed, for the words the page shows (`errorStore` says only that something did). */
export let failureStore: Writable<Failure | null> = writable(null);
export let resetValuesStore: Writable<boolean> = writable(false);
