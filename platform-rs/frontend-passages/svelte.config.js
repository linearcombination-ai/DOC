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
      $kit: '../frontend-kit/src'
    }
  }
}

export default config
