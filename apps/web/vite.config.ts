import { svelte } from '@sveltejs/vite-plugin-svelte'
import { svelteTesting } from '@testing-library/svelte/vite'
import { defineConfig } from 'vitest/config'

// Where `npm run dev` sends requests to the API.
const server = process.env.DSOT_DEV_SERVER ?? 'http://127.0.0.1:8080'

export default defineConfig({
  plugins: [svelte(), svelteTesting()],
  build: { target: 'es2022', modulePreload: { polyfill: false } },
  server: {
    port: 5173,
    strictPort: true,
    proxy: {
      '/api': {
        target: server,
        changeOrigin: true,
        // The server refuses requests of other origins if it has no login.
        configure: (proxy) => {
          proxy.on('proxyReq', (request) => request.setHeader('origin', server))
        },
      },
    },
  },
  test: {
    environment: 'jsdom',
    include: ['tests/**/*.test.ts'],
    setupFiles: ['tests/setup.ts'],
    restoreMocks: true,
  },
})
