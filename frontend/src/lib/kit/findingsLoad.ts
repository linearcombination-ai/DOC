// The fetch of a findings list, one implementation for the three apps (DOC reads `<file server>/<key>.findings.json`, STET and Passages the summary their API serves for
// the same file: `findings.ts` reads either). The second file of the kit that may call `fetch` (after `noBible.ts`; the fence script names both): the captain asked for one
// helper, and the reading rules stay pure in `findings.ts`. Imports only `svelte/store` and `findings.ts`.
import { writable } from 'svelte/store'
import type { Readable } from 'svelte/store'
import { parseFindings } from './findings'
import type { DocFinding } from './findings'

/**
 * Fetch and read a findings list. Every way of not getting it is an empty list, never an error: no file (the Python stack writes none: 404), the setting `DOC_FINDINGS` off
 * (no file), a network error, a body that is not JSON, JSON that is not a list. `fetchImpl` is the browser's `fetch` unless a test gives one.
 */
export async function fetchFindings(url: string, fetchImpl: typeof fetch = (...args) => fetch(...args)): Promise<DocFinding[]> {
  try {
    const response = await fetchImpl(url, { cache: 'no-store' })
    if (!response.ok) return []
    return parseFindings(await response.json())
  } catch {
    return []
  }
}

export type FindingsLoader = {
  /** The findings of the address last asked for (empty while it loads, and when there are none). */
  findings: Readable<DocFinding[]>
  /** Ask for an address (`''` clears). A document generated again changes the address: the answer of an earlier ask never replaces the answer of a later one. */
  load: (url: string, fetchImpl?: typeof fetch) => Promise<void>
}

export function createFindingsLoader(): FindingsLoader {
  const findings = writable<DocFinding[]>([])
  let latest = 0
  return {
    findings: { subscribe: findings.subscribe },
    async load(url, fetchImpl) {
      const mine = ++latest
      findings.set([])
      if (url === '') return
      const found = await fetchFindings(url, fetchImpl)
      if (mine === latest) findings.set(found)
    }
  }
}
