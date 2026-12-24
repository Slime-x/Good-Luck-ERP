import { readFileSync } from 'node:fs'
import tailwindcss from '@tailwindcss/vite'
import react from '@vitejs/plugin-react'
import { configDefaults, defineConfig } from 'vitest/config'

const tauri = JSON.parse(
  readFileSync(new URL('./src-tauri/tauri.conf.json', import.meta.url), 'utf8'),
) as { build: { devUrl: string }; app: { security: { devCsp: string } } }
const devUrl = new URL(tauri.build.devUrl)

export default defineConfig({
  plugins: [react(), tailwindcss()],
  clearScreen: false,
  server: {
    host: devUrl.hostname,
    port: Number(devUrl.port),
    strictPort: true,
    headers: { 'Content-Security-Policy': tauri.app.security.devCsp },
    watch: { ignored: ['**/src-tauri/**'] },
  },
  test: {
    environment: 'jsdom',
    exclude: [...configDefaults.exclude, 'viewer/**'],
    setupFiles: ['./src/test/setup.ts'],
  },
})
