// The early warning: a language that has no Bible text in the catalog cannot be used for a STET document (the job fails with `no_usfm_resource`). The API lists those
// languages once (`GET /stet/languages_without_bible`, from the catalog, no clone); the page keeps the list and checks a selection against it, so a person learns
// when they choose the language and not after waiting. Pure functions: no Svelte, no network.

/** The selected languages (`"code, name"` as the language lists carry them) that are in the list of languages without a Bible, as `[code, name]`. */
export function lackingBible(selected: Array<string | null | undefined>, withoutBible: string[]): Array<[string, string]> {
  const out: Array<[string, string]> = []
  for (const entry of selected) {
    if (!entry) continue
    const at = entry.indexOf(', ')
    const code = at < 0 ? entry : entry.slice(0, at)
    const name = at < 0 ? entry : entry.slice(at + 2)
    if (withoutBible.includes(code) && !out.some(([c]) => c === code)) out.push([code, name])
  }
  return out
}
