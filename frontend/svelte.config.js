import adapter from '@sveltejs/adapter-node'
import { vitePreprocess } from '@sveltejs/vite-plugin-svelte'

/** @type {import('@sveltejs/kit').Config} */
const config = {
  // Consult https://kit.svelte.dev/docs/integrations#preprocessors
  // for more information about preprocessors
  preprocess: [vitePreprocess({ postcss: true })],

  kit: {
    // adapter-auto only supports some environments, see https://kit.svelte.dev/docs/adapter-auto for a list.
    // If your environment is not supported or you settled on a specific environment, switch out the adapter.
    // See https://kit.svelte.dev/docs/adapters for more information about adapters.
    adapter: adapter(),
    alias: {
      // the platform's language machinery (docs/L10N.md, Stage 4b): a byte-identical copy of platform-rs/frontend-kit (the loader, the picker, the task-state table),
      // kept in step by a test of the Rust crate doc-l10n; this directory is built on its own (context frontend/), so it cannot reach the kit by a relative path
      $kit: './src/lib/kit',
      // the English message files of the web catalog (crates/doc-l10n/catalog/web), copied here for the same reason and checked by the same test
      $catalog: './src/lib/catalog'
    }
  }
}

export default config
