import { createHash } from 'node:crypto'
import { readFile, writeFile } from 'node:fs/promises'
import { basename, join } from 'node:path'
import type { Plugin } from 'vite'

export const headers = {
  'Content-Security-Policy': [
    "default-src 'none'",
    "script-src 'self' 'wasm-unsafe-eval'",
    "worker-src 'self'",
    "connect-src 'self'",
    "style-src 'self'",
    "font-src 'self'",
    "img-src 'self' blob:",
    "manifest-src 'self'",
    "base-uri 'none'",
    "form-action 'none'",
    "frame-ancestors 'none'",
  ].join('; '),
  'X-Content-Type-Options': 'nosniff',
  'Referrer-Policy': 'no-referrer',
  'Cache-Control': 'no-cache',
}

const publicFiles = [
  'manifest.webmanifest',
  'icon-192.png',
  'icon-512.png',
  'apple-touch-icon.png',
]
const licenses = ['inter-OFL.txt', 'sambat-Apache-2.0.txt', 'sambat-NOTICE.txt']

export function offlineBuild(): Plugin {
  return {
    name: 'glf-viewer-offline',
    apply: 'build',
    async writeBundle(options, bundle) {
      const output = options.dir
      if (!output || !Object.hasOwn(bundle, 'index.html')) return
      const files = [...Object.keys(bundle), ...publicFiles]
        .filter(
          (file) =>
            file === basename(file) || /^assets\/[a-zA-Z0-9_.-]+$/.test(file),
        )
        .sort()
      // The official SQLite bundle emits an optional proxy for its disabled persistent VFS.
      const application = files.filter(
        (file) => !file.startsWith('assets/sqlite3-opfs-async-proxy-'),
      )
      const template = await readFile(
        new URL('./offline-worker.js', import.meta.url),
        'utf8',
      )
      const digest = createHash('sha256').update(template)
      for (const file of application)
        digest.update(file).update(await readFile(join(output, file)))
      const source = `const CACHE_VERSION = ${JSON.stringify(digest.digest('hex'))}\nconst APPLICATION_FILES = ${JSON.stringify(application)}\n${template}`
      await Promise.all([
        writeFile(join(output, 'sw.js'), source),
        writeFile(
          join(output, '_headers'),
          '/*\n' +
            Object.entries(headers)
              .map(([name, value]) => `  ${name}: ${value}\n`)
              .join(''),
        ),
        ...licenses.map(async (name) => {
          const bytes = await readFile(
            new URL(`../public/licenses/${name}`, import.meta.url),
          )
          await writeFile(join(output, name), bytes)
        }),
      ])
    },
  }
}
