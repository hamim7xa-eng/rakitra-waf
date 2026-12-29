// SPDX-License-Identifier: AGPL-3.0-only
import { fileURLToPath } from 'node:url';
import { svelte } from '@sveltejs/vite-plugin-svelte';
import tailwindcss from '@tailwindcss/vite';
import { defineConfig } from 'vitest/config';

export default defineConfig({
  plugins: [tailwindcss(), svelte()],
  resolve: {
    alias: { $lib: fileURLToPath(new URL('./src/lib', import.meta.url)) },
    // Vitest needs the browser build of Svelte.
    conditions: process.env.VITEST ? ['browser'] : undefined,
  },
  // The panel's CSP only allows its own files, so nothing may be inlined as data: URLs.
  // The licenses go into the packages, see scripts/licenses.js.
  build: { assetsInlineLimit: 0, manifest: true, license: true },
  // The server refuses changes when Host and Origin differ, so Host has to stay as it is.
  server: { proxy: { '/api': { target: 'http://127.0.0.1:9180', changeOrigin: false } } },
  test: {
    environment: 'jsdom',
    include: ['tests/**/*.test.ts'],
    setupFiles: ['tests/setup.ts'],
    testTimeout: 30_000,
    globals: true,
  },
});
