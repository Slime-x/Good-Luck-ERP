const { chromium } = require('playwright-core')
const { createServer } = require('node:http')
const { readFile, readdir, mkdtemp, rm } = require('node:fs/promises')
const { extname, join, resolve } = require('node:path')
const assert = require('node:assert/strict')

async function run() {
  const fixture = process.argv[2]
  assert(fixture)
  const book = join(fixture, 'exports/good-luck-footwear.xlsx')
  const files = await readdir(join(fixture, 'backups'))
  const database = join(
    fixture,
    'backups',
    files.find((file) => /^erp-v0012-r101-.*\.sqlite3$/.test(file)),
  )
  const dist = resolve(__dirname, '../dist')
  const script = await readFile(join(dist, 'sw.js'), 'utf8')
  const headers = Object.fromEntries(
    (await readFile(join(dist, '_headers'), 'utf8'))
      .trimEnd()
      .split('\n')
      .slice(1)
      .map((line) => {
        const separator = line.indexOf(':')
        return [
          line.slice(0, separator).trim(),
          line.slice(separator + 1).trim(),
        ]
      }),
  )
  const mime = {
    '.html': 'text/html',
    '.js': 'text/javascript',
    '.css': 'text/css',
    '.wasm': 'application/wasm',
    '.png': 'image/png',
    '.woff2': 'font/woff2',
    '.webmanifest': 'application/manifest+json',
  }
  const app = '/erp-viewer/'
  let release = 1
  const served = []
  const server = createServer(async (request, response) => {
    const path = new URL(request.url, 'http://localhost').pathname
    served.push([request.method, path])
    const file = path.slice(app.length) || 'index.html'
    if (
      !path.startsWith(app) ||
      !/^(?:assets\/)?[\w.-]+$/.test(file) ||
      file === '..'
    ) {
      response.writeHead(404).end()
      return
    }
    if (release === 2 && file === 'manifest.webmanifest') {
      response.writeHead(503).end()
      return
    }
    try {
      const body =
        file === 'sw.js' && release !== 1
          ? Buffer.from(
              script.replace(
                /^(const CACHE_VERSION = "[^"]+)(")/,
                `$1-review-${release}$2`,
              ),
            )
          : file === 'index.html' && release !== 1
            ? Buffer.from(
                (await readFile(join(dist, file), 'utf8')).replace(
                  '</head>',
                  `<meta name="test-release" content="${release}"></head>`,
                ),
              )
            : await readFile(join(dist, file))
      response.writeHead(200, {
        ...headers,
        'Content-Type': mime[extname(file)] ?? 'application/octet-stream',
      })
      response.end(body)
    } catch {
      response.writeHead(404).end()
    }
  })
  await new Promise((resolve, reject) => {
    server.once('error', reject)
    server.listen(0, '127.0.0.1', resolve)
  })
  const url = `http://127.0.0.1:${server.address().port}${app}`
  const profile = await mkdtemp('/tmp/glf-offline-profile-')
  let context
  const state = async (page) =>
    await page.evaluate(async () => ({
      keys: await caches.keys(),
      local: Object.keys(localStorage),
      session: sessionStorage.length,
      indexed: (await indexedDB.databases()).length,
    }))
  try {
    context = await chromium.launchPersistentContext(profile, {
      executablePath: process.env.GLF_M13_CHROMIUM || '/usr/bin/chromium',
      headless: true,
      args: ['--disable-background-networking', '--disable-component-update'],
    })
    const online = context.pages()[0]
    online.setDefaultTimeout(10000)
    await online.goto(url)
    await online
      .getByText('Offline reopening is ready on this browser.', { exact: true })
      .waitFor()
    const pre = await state(online)
    assert.equal(pre.keys.length, 1)
    const paths = await online.evaluate(
      async (key) =>
        (await (await caches.open(key)).keys()).map(
          (request) => new URL(request.url).pathname,
        ),
      pre.keys[0],
    )
    assert(paths.includes(app + 'index.html'))
    assert(paths.some((path) => path.endsWith('.wasm')))
    assert(paths.some((path) => path.endsWith('.woff2')))
    assert(
      paths.every((path) =>
        /^\/erp-viewer\/(?:index\.html|manifest\.webmanifest|[\w-]+\.png|assets\/[\w.-]+\.(?:js|css|woff2|wasm))$/.test(
          path,
        ),
      ),
    )
    await context.setOffline(true)
    const page = await context.newPage()
    page.setDefaultTimeout(10000)
    await page.goto(url)
    assert.equal(await page.evaluate(() => navigator.onLine), false)
    await page
      .getByText('Offline reopening is ready on this browser.', { exact: true })
      .waitFor()

    await page.getByLabel('Excel workbook', { exact: true }).setInputFiles(book)
    await page.getByRole('button', { name: 'Excel · Revision 101' }).waitFor()
    await page.getByLabel('Replace ERP export').setInputFiles(database)
    await page.getByRole('button', { name: 'SQLite · Revision 101' }).waitFor()
    await page.getByRole('button', { name: 'Reports', exact: true }).click()
    await page.getByRole('table', { name: 'Report results' }).waitFor()
    assert.deepEqual(await state(page), pre)
    await context.setOffline(false)
    release = 2
    await page.evaluate(async () => {
      const registration = await navigator.serviceWorker.ready
      const finished = new Promise((resolve) => {
        registration.addEventListener(
          'updatefound',
          () => {
            const installing = registration.installing
            installing.addEventListener('statechange', () => {
              if (installing.state === 'redundant') resolve()
            })
          },
          { once: true },
        )
      })
      await registration.update()
      await finished
    })
    assert.deepEqual(
      (await state(page)).keys,
      pre.keys,
      'A failed app update must release its incomplete cache',
    )
    await page.getByRole('button', { name: 'SQLite · Revision 101' }).waitFor()
    release = 3
    await page.evaluate(async () => {
      await (await navigator.serviceWorker.ready).update()
    })
    await page.getByText(/An app update is ready/).waitFor()
    await page.getByRole('button', { name: 'SQLite · Revision 101' }).waitFor()
    assert.equal((await state(page)).keys.length, 2)
    assert.equal(await page.locator('meta[name="test-release"]').count(), 0)
    await online.close()
    await page.close()
    const updated = await context.newPage()
    updated.setDefaultTimeout(12000)
    await updated.goto(url)
    await updated.waitForFunction(async (prior) => {
      const keys = await caches.keys()
      return keys.length === 1 && keys[0] !== prior
    }, pre.keys[0])
    const savedVersion = await updated.evaluate(async () => {
      const result = await caches.match(new URL('index.html', location.href))
      return (
        result &&
        (await result.text()).includes('name="test-release" content="3"')
      )
    })
    assert.equal(
      savedVersion,
      true,
      'Updated cache must contain the second build HTML',
    )
    await updated.waitForFunction(
      () => navigator.serviceWorker.controller?.state === 'activated',
    )
    await context.setOffline(true)
    const navigation = await updated.reload()
    assert(
      navigation.fromServiceWorker(),
      'Expected an offline navigation from the service worker',
    )
    assert.equal(
      await updated
        .locator('meta[name="test-release"]')
        .getAttribute('content'),
      '3',
    )
    await updated.getByRole('heading', { name: 'Open an ERP export' }).waitFor()
    await updated.getByLabel('SQLite transfer snapshot').setInputFiles(database)
    await updated
      .getByRole('button', { name: 'SQLite · Revision 101' })
      .waitFor()
    await updated.getByRole('button', { name: 'Data', exact: true }).click()
    await updated
      .getByRole('button', { name: 'Clear data', exact: true })
      .click()
    await updated.getByRole('heading', { name: 'Open an ERP export' }).waitFor()
    const post = await state(updated)
    assert.deepEqual(
      { local: post.local, session: post.session, indexed: post.indexed },
      { local: [], session: 0, indexed: 0 },
    )
    assert(
      served.every(
        ([method, path]) => method === 'GET' && path.startsWith(app),
      ),
    )
    console.log(
      JSON.stringify(
        {
          offline: ['Excel', 'SQLite', 'reports', 'reopen', 'clear'],
          update:
            'failed install retained the old build; complete update waited for open tabs, then activated',
          cachedAppPaths: paths,
        },
        null,
        2,
      ),
    )
  } finally {
    await context?.close()
    await rm(profile, { recursive: true })
    await new Promise((resolve) => server.close(resolve))
  }
}
run().catch((error) => {
  console.error(error)
  process.exitCode = 1
})
