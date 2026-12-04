// The words of the Passages pages: the English of the `common` and `passages` areas of the platform's web catalog (crates/doc-l10n/catalog/web, read through the
// `$catalog` alias), and the language machinery of the kit. English is what the page is built with; another language is fetched from the API (docs/L10N.md).
import { env } from '$env/dynamic/public'
import { createL10n } from '$kit/l10n/createL10n'
import common from '$catalog/common/en.json'
import passages from '$catalog/passages/en.json'

export const l10n = createL10n({ english: { ...common, ...passages }, apiBase: env.PUBLIC_BACKEND_API_URL ?? '' })
export const { t, language, direction, languages, setLanguage, init: initL10n } = l10n
