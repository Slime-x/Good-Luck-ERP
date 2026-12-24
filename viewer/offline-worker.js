/* Build-specific CACHE_VERSION and APPLICATION_FILES are prepended by Vite. */
const scope = new URL(self.registration.scope)
const prefix = `glf-viewer|${scope.href}|`
const cacheName = prefix + CACHE_VERSION
const entry = new URL('index.html', scope).href
const assets = new Set(
  APPLICATION_FILES.map((file) => new URL(file, scope).href),
)

self.addEventListener('install', (event) => {
  // Installation succeeds only when the complete build is available.
  event.waitUntil(
    (async () => {
      const cache = await caches.open(cacheName)
      try {
        await cache.addAll(
          [...assets].map(
            (url) =>
              new Request(url, {
                cache: 'reload',
                credentials: 'omit',
                redirect: 'error',
              }),
          ),
        )
      } catch (error) {
        await caches.delete(cacheName)
        throw error
      }
    })(),
  )
})

self.addEventListener('activate', (event) => {
  // The default lifecycle waits for tabs using the previous build to close.
  event.waitUntil(
    caches.keys().then(async (names) => {
      await Promise.all(
        names
          .filter((name) => name.startsWith(prefix) && name !== cacheName)
          .map((name) => caches.delete(name)),
      )
      await self.clients.claim()
    }),
  )
})

self.addEventListener('fetch', (event) => {
  const request = event.request
  if (request.method !== 'GET') return
  const address = new URL(request.url)
  if (address.origin !== scope.origin || address.search) return
  const target =
    request.mode === 'navigate' && address.href === scope.href
      ? entry
      : address.href
  if (!assets.has(target)) return
  event.respondWith(
    caches.open(cacheName).then(async (cache) => {
      const response = await cache.match(target)
      return response ?? fetch(request)
    }),
  )
})
