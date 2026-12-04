import adapter from '@sveltejs/adapter-node'
import { vitePreprocess } from '@sveltejs/vite-plugin-svelte'

/** @type {import('@sveltejs/kit').Config} */
const config = {
  preprocess: [vitePreprocess({ postcss: true })],

  kit: {
    // the same adapter as DOC's frontend: public environment variables are read at run time ($env/dynamic/public), as DOC's are
    adapter: adapter(),
    // DOC's frontend serves its own assets under /_app; the gateway sends /passages and this directory here, everything else to DOC
    appDir: '_passages_app',
    alias: {
      // the thin kit shared with DOC's look (presentational components only: props and slots, no store, no fetch)
      $kit: '../frontend-kit/src',
      // the English message files of the platform's web catalog (docs/L10N.md): the same files the Rust crate doc-l10n serves the translations of
      $catalog: '../crates/doc-l10n/catalog/web',
      // the kit sits outside this package, so a bare import in the kit would be looked for beside the kit, where there is no node_modules: point it at ours
      'intl-messageformat': './node_modules/intl-messageformat'
    }
  }
}

export default config
