import { useEffect, useState } from 'react'

type OfflineState =
  'preparing' | 'ready' | 'update' | 'unavailable' | 'development'

export function useOffline() {
  const [status, setStatus] = useState<OfflineState>(
    import.meta.env.PROD ? 'preparing' : 'development',
  )
  useEffect(() => {
    if (!import.meta.env.PROD) return
    if (!window.isSecureContext || !('serviceWorker' in navigator)) {
      setStatus('unavailable')
      return
    }
    const lifecycle = new AbortController()
    const signal = lifecycle.signal
    const change = (state: OfflineState) => {
      if (!signal.aborted) setStatus(state)
    }
    const url = new URL('sw.js', window.location.href)
    const workers = navigator.serviceWorker
    const registrationForPage = async () =>
      (await workers.getRegistration(url)) ??
      workers.register(url, { updateViaCache: 'none' })
    void registrationForPage().then(
      (registration) => {
        if (signal.aborted) return
        const check = () => {
          if (registration.waiting && navigator.serviceWorker.controller)
            change('update')
          else if (registration.active?.state === 'activated') change('ready')
          else if (registration.installing?.state === 'redundant')
            change('unavailable')
        }
        const watch = () => {
          const installing = registration.installing
          installing?.addEventListener(
            'statechange',
            () => {
              if (installing.state === 'redundant' && !registration.active)
                change('unavailable')
              else check()
            },
            { signal },
          )
        }
        registration.addEventListener('updatefound', watch, { signal })
        navigator.serviceWorker.addEventListener('controllerchange', check, {
          signal,
        })
        watch()
        check()
        void navigator.serviceWorker.ready.then(check)
        const update = () => {
          if (navigator.onLine)
            void registration.update().catch(() => undefined)
        }
        window.addEventListener('focus', update, { signal })
        window.addEventListener('online', update, { signal })
        if (registration.active) update()
      },
      () => change('unavailable'),
    )
    return () => lifecycle.abort()
  }, [])
  return status
}
