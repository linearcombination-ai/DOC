import { sveltekit } from '@sveltejs/kit/vite'
import { defineConfig } from 'vitest/config'

export default defineConfig({
  plugins: [sveltekit()],
  build: {
    emptyOutDir: true // deletes the dist folder before building
  },
  server: {
    fs: { allow: ['..'] } // the kit lives beside this package
  },
  test: {
    include: ['src/**/*.{test,spec}.{js,ts}', '../frontend-kit/src/**/*.{test,spec}.{js,ts}']
  }
})
