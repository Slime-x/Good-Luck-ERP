const assert = require('node:assert/strict')
const { mkdtemp, readdir, rm, writeFile } = require('node:fs/promises')
const { tmpdir } = require('node:os')
const { join, resolve } = require('node:path')
const { chromium, firefox, webkit } = require('playwright-core')
const { hostBuild, browserStorage, stagePath } = require('./m13e-browser.cjs')

async function files(directory) {
  const backups = join(directory, 'backups')
  const snapshots = (await readdir(backups)).filter((name) =>
    /^erp-v0022-r111-.*\.sqlite3$/.test(name),
  )
  assert.equal(snapshots.length, 1)
  return [
    join(directory, 'exports/good-luck-footwear.xlsx'),
    join(backups, snapshots[0]),
  ]
}

async function assertImport(page, fixture, format) {
  const picker = page.locator('input[type=file]')
  await picker.first().setInputFiles(fixture)
  await page
    .getByRole('button', { name: `${format} · Revision 111`, exact: true })
    .waitFor()
  for (const [label, value] of [
    ['Customer outstanding', 'NPR 437.00'],
    ['Supplier payable', 'NPR 50.00'],
    ['Dispatch revenue', 'NPR 2,267.00'],
    ['Sales-based estimated margin', 'NPR 307.00'],
    ['Known realised estimate', 'NPR 314.00'],
  ]) {
    assert(
      (await page.locator('.metric').allTextContents()).some((item) =>
        item.includes(label + value),
      ),
    )
  }
  const mobile = page.getByLabel('Viewer module', { exact: true })
  if (await mobile.isVisible()) await mobile.selectOption('reports')
  else await page.getByRole('button', { name: 'Reports', exact: true }).click()
  await page
    .getByRole('button', { name: 'Correction history', exact: true })
    .click()
  const table = page.getByRole('table', { name: 'Report results', exact: true })
  await table.waitFor()
  for (const evidence of [
    'NPR 95.00 credit',
    'NPR 64.00 cost per pair',
    'NPR 50.00',
    'D-83/0005',
    'P-83/0005',
  ]) {
    await page.waitForFunction(
      (value) =>
        document
          .querySelector('table[aria-label="Report results"]')
          ?.textContent.includes(value),
      evidence,
    )
  }
}

async function run() {
  const [engine, directory, output] = process.argv.slice(2)
  const fixtures = await files(resolve(directory))
  const requests = []
  const trace = []
  const errors = []
  const stage = { current: 'desktop' }
  const app = await hostBuild(trace, stage)
  const profile = await mkdtemp(join(tmpdir(), 'glf-m14e-viewer-'))
  let context
  try {
    context = await { chromium, firefox, webkit }[
      engine
    ].launchPersistentContext(profile, {
      viewport: { width: 1440, height: 900 },
      ...(engine === 'chromium' ? { executablePath: '/usr/bin/chromium' } : {}),
    })
    context.on('request', (request) => {
      requests.push([
        request.url(),
        request.method(),
        request.postDataBuffer()?.byteLength ?? 0,
      ])
    })
    context.on('page', (page) =>
      page.on('pageerror', (error) => errors.push(error.message)),
    )
    const page = await context.newPage()
    await page.goto(app.url)
    const version = await page.evaluate(() => navigator.userAgent)
    await page
      .getByText('Offline reopening is ready on this browser.', { exact: true })
      .waitFor()
    await assertImport(page, fixtures[0], 'Excel')
    await page.reload()
    await assertImport(page, fixtures[1], 'SQLite')
    const firstStorage = await browserStorage(page)
    console.log(`${engine}: desktop Excel and SQLite passed`)

    for (const [width, height] of [
      [390, 844],
      [360, 800],
    ]) {
      stage.current = `viewport-${width}`
      await page.setViewportSize({ width, height })
      await page.reload()
      await assertImport(page, fixtures[0], 'Excel')
      assert(
        await page.evaluate(
          () => document.documentElement.scrollWidth === innerWidth,
        ),
      )
      await page.reload()
      await assertImport(page, fixtures[1], 'SQLite')
      assert(
        await page.evaluate(
          () => document.documentElement.scrollWidth === innerWidth,
        ),
      )
      console.log(`${engine}: ${width} × ${height} viewport passed`)
    }

    await context.setOffline(true)
    await new Promise((done) => {
      app.server.close(done)
      app.server.closeAllConnections()
    })
    stage.current = 'offline'
    const offline = await context.newPage()
    await offline.goto(app.url)
    await assertImport(offline, fixtures[0], 'Excel')
    await offline.reload()
    await assertImport(offline, fixtures[1], 'SQLite')
    await offline
      .getByRole('button', { name: 'Use dark theme', exact: true })
      .click()
    assert.equal(
      await offline.locator('html').getAttribute('data-theme'),
      'dark',
    )
    const offlineStorage = await browserStorage(offline)
    for (const storage of [firstStorage, offlineStorage]) {
      assert.deepEqual(
        storage.caches.map((entry) => entry.paths),
        [app.allowed],
      )
      assert.deepEqual(storage.session, [])
      assert.equal(storage.cookies, '')
      assert(storage.local.every(([key]) => key === 'glf-viewer-theme'))
      if (storage.indexed !== null) assert.deepEqual(storage.indexed, [])
      if (storage.opfs !== null) assert.deepEqual(storage.opfs, [])
    }
    assert(
      requests.every(
        ([url, method, bytes]) =>
          new URL(url).origin === new URL(app.url).origin &&
          method === 'GET' &&
          bytes === 0,
      ),
    )
    const allowed = new Set([...app.allowed, stagePath, stagePath + 'sw.js'])
    assert(
      trace.every(
        ({ stage, method, path, body, status }) =>
          stage !== 'offline' &&
          method === 'GET' &&
          allowed.has(path) &&
          body === 0 &&
          status === 200,
      ),
    )
    assert.deepEqual(errors, [])
    await writeFile(
      output,
      JSON.stringify(
        {
          engine,
          version,
          firstStorage,
          offlineStorage,
          requests,
          trace,
        },
        null,
        2,
      ),
    )
    console.log(
      `${engine}: XLSX and SQLite correction history on desktop and two phone viewports, offline reopen, theme and asset-only cache passed.`,
    )
  } catch (error) {
    const page = context?.pages().at(-1)
    if (page) {
      const view = await page
        .locator('main')
        .innerText({ timeout: 2000 })
        .catch(() => '')
      console.error(`${engine} stage ${stage.current}\n${view.slice(0, 2000)}`)
    }
    throw error
  } finally {
    await context?.close()
    await rm(profile, { recursive: true })
    if (app.server.listening)
      await new Promise((done) => app.server.close(done))
  }
}

run().catch((error) => {
  console.error(error)
  process.exitCode = 1
})
