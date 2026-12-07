// The resource types the page offers: how one entry of the basket is read, what it is called on the screen, and the rule that Translation Notes and Condensed
// Translation Notes exclude each other.
//
// The API gives `[code, name]` pairs (the name is English, from a fixed table), and the page keeps one string per entry, `<language>, <code>, <name>`, as the value of its
// checkboxes and as the item of the basket. Logic reads the CODE (`tn`, `tn-condensed`), never the name: the name is only what is shown, and in another language it is a
// translation (docs/L10N.md, "Resource type names"). Nothing here imports Svelte, a store or the environment, so a unit test can read all of it.

/**
 * The web catalog message of each resource type that has a generic name: the ids are written out (not built from the code) so that the catalog test that finds the ids
 * the pages use sees them. The types that are not here (`cuv`, `ayt`, `tbi`, `blv`, `f10`, `nav`, `bpb`) are Bibles with a title of their own, the same in every
 * language: they are shown as the server gives them.
 */
export const RESOURCE_TYPE_IDS = {
  bc: 'doc_resource_type_bc',
  reg: 'doc_resource_type_reg',
  rg: 'doc_resource_type_rg',
  tn: 'doc_resource_type_tn',
  'tn-condensed': 'doc_resource_type_tn_condensed',
  tq: 'doc_resource_type_tq',
  tw: 'doc_resource_type_tw',
  ugnt: 'doc_resource_type_ugnt',
  uhb: 'doc_resource_type_uhb',
  ulb: 'doc_resource_type_ulb'
} as const

export type ResourceTypeId = (typeof RESOURCE_TYPE_IDS)[keyof typeof RESOURCE_TYPE_IDS]

export const TN_CODE = 'tn'
export const TN_CONDENSED_CODE = 'tn-condensed'

const SEPARATOR = ', '

/**
 * The three fields of an entry: the language code, the resource type code and the name. Only the first two separators count: the name is everything after them, so a
 * name that has a comma in it (a translation may) is whole. A field that is not there is `undefined`.
 */
export function splitResourceType(
  entry: string | undefined
): [string | undefined, string | undefined, string | undefined] {
  if (entry === undefined || entry === null) return [undefined, undefined, undefined]
  const first = entry.indexOf(SEPARATOR)
  if (first < 0) return [entry, undefined, undefined]
  const second = entry.indexOf(SEPARATOR, first + SEPARATOR.length)
  if (second < 0) return [entry.slice(0, first), entry.slice(first + SEPARATOR.length), undefined]
  return [
    entry.slice(0, first),
    entry.slice(first + SEPARATOR.length, second),
    entry.slice(second + SEPARATOR.length)
  ]
}

/** The entry of the basket for a language, a code and the name the server gave: the inverse of `splitResourceType`. */
export function joinResourceType(lang: string, code: string, name: string): string {
  return [lang, code, name].join(SEPARATOR)
}

/**
 * The text to show for a resource type: the web catalog's name for its code in the reader's language when the code has a generic name, else the name the server gave
 * (a Bible's own title, or a code this table does not know). `t` falls back to the English message for a language that has none, which is the server's name.
 */
export function resourceTypeText(
  code: string | undefined,
  serverName: string | undefined,
  t: (id: ResourceTypeId) => string
): string {
  const id =
    code === undefined
      ? undefined
      : (RESOURCE_TYPE_IDS as Record<string, ResourceTypeId | undefined>)[code]
  return id ? t(id) : (serverName ?? code ?? '')
}

/** `resourceTypeText` for an entry of the basket. */
export function resourceTypeDisplayName(entry: string, t: (id: ResourceTypeId) => string): string {
  const [, code, name] = splitResourceType(entry)
  return resourceTypeText(code, name, t)
}

/**
 * Translation Notes and Condensed Translation Notes of one language are not both selected: of a pair that has just come about, the one that was already there before
 * is kept when it was `tn` (the condensed one was just added, so `tn` goes), else `tn-condensed` goes. Compares the codes, so it is the same in every language of the page.
 * Gives the new list and whether anything was removed.
 */
export function enforceNotesExclusivity(
  current: string[],
  previous: string[]
): { items: string[]; changed: boolean } {
  let items = [...current]
  let changed = false
  const langOf = (entry: string) => splitResourceType(entry)[0]
  const codeOf = (entry: string) => splitResourceType(entry)[1]
  for (const lang of new Set(items.map(langOf))) {
    const mine = items.filter((entry) => langOf(entry) === lang)
    if (
      !(
        mine.some((e) => codeOf(e) === TN_CODE) && mine.some((e) => codeOf(e) === TN_CONDENSED_CODE)
      )
    )
      continue
    const before = previous.filter((entry) => langOf(entry) === lang)
    const hadTn = before.some((e) => codeOf(e) === TN_CODE)
    const hadCondensed = before.some((e) => codeOf(e) === TN_CONDENSED_CODE)
    // "Condensed" was just checked: remove the standard notes; otherwise the standard notes were just checked (or the state is ambiguous): remove the condensed ones
    const remove = hadTn && !hadCondensed ? TN_CODE : TN_CONDENSED_CODE
    items = items.filter((entry) => !(langOf(entry) === lang && codeOf(entry) === remove))
    changed = true
  }
  return { items, changed }
}
