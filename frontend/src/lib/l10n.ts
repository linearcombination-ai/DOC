// The words of DOC's own pages: the English of the `common` and `doc` areas of the platform's web catalog (crates/doc-l10n/catalog/web, copied to `$catalog`), and the
// language machinery of the kit (`$kit`, a copy of platform-rs/frontend-kit). English is what the page is built with, so every page reads the same without a network
// call; another language is fetched from the API only where the API has the catalog route (docs/L10N.md, Stage 4b).
import { env } from '$env/dynamic/public'
import { createL10n } from '$kit/l10n/createL10n'
import common from '$catalog/common/en.json'
import doc from '$catalog/doc/en.json'

export const l10n = createL10n({
  english: { ...common, ...doc },
  apiBase: env.PUBLIC_BACKEND_API_URL ?? ''
})
export const { t, language, direction, languages, setLanguage } = l10n

/**
 * Ask the server which languages it offers and use the stored choice, else the browser's language. Only where the server has the catalog route: DOC's own
 * stack (Python) has none, so there the page stays English with no request and no picker; the platform's stack sets `PUBLIC_L10N_WEB=true` for this service.
 */
export function initL10n(): Promise<void> | undefined {
  if (env.PUBLIC_L10N_WEB !== 'true') return undefined
  return l10n.init()
}
