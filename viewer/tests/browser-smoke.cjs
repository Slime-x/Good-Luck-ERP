const { chromium } = require('playwright-core')
const { readdir, mkdtemp, rm } = require('node:fs/promises')
const { join } = require('node:path')
const assert = require('node:assert/strict')

async function main() {
  const fixture = process.argv[2]
  assert(fixture)
  const file = (await readdir(join(fixture, 'backups'))).find((path) =>
    /^erp-v0012-r101-.*\.sqlite3$/.test(path),
  )
  assert(file)
  const profile = await mkdtemp('/tmp/glf-m13-browser-profile-')
  const url = 'http://127.0.0.1:4174'
  const context = await chromium.launchPersistentContext(profile, {
    executablePath: process.env.GLF_M13_CHROMIUM || '/usr/bin/chromium',
    headless: true,
    args: [
      '--disable-background-networking',
      '--disable-component-update',
      '--no-first-run',
    ],
  })
  try {
    const requests = [],
      errors = []
    context.on('request', (request) =>
      requests.push([request.method(), request.url(), request.postData()]),
    )
    const page = context.pages()[0]
    page.setDefaultTimeout(8000)
    page.on('pageerror', (error) => errors.push(error.message))
    await page.goto(url)
    await page
      .getByText('Offline reopening is ready on this browser.', { exact: true })
      .waitFor()
    const openExcel = page.getByRole('button', { name: /Open Excel file/ })
    await openExcel.focus()
    assert(
      await openExcel.evaluate((element) => element === document.activeElement),
    )
    const chooser = page.waitForEvent('filechooser')
    await page.keyboard.press('Enter')
    const started = performance.now()
    await (
      await chooser
    ).setFiles(join(fixture, 'exports/good-luck-footwear.xlsx'))
    await page.getByRole('heading', { name: 'Overview', exact: true }).waitFor()
    await page.getByText('NPR 360.00', { exact: true }).waitFor()
    await page.getByRole('button', { name: 'Excel · Revision 101' }).waitFor()
    const xlsxMs = Math.round(performance.now() - started)
    const input = page.getByLabel('Replace ERP export')
    await input.setInputFiles({
      name: 'damaged.xlsx',
      mimeType: 'application/octet-stream',
      buffer: Buffer.from('invalid'),
    })
    await page.getByRole('alert').waitFor()
    await page.getByRole('button', { name: 'Excel · Revision 101' }).waitFor()
    const replacement = performance.now()
    await input.setInputFiles(join(fixture, 'backups', file))
    await page.getByRole('button', { name: 'SQLite · Revision 101' }).waitFor()
    const sqliteMs = Math.round(performance.now() - replacement)
    await page.getByRole('button', { name: 'Use dark theme' }).click()
    assert.equal(await page.locator('html').getAttribute('data-theme'), 'dark')
    await page.getByRole('button', { name: 'Use light theme' }).click()
    await page.getByRole('button', { name: 'Stock alerts' }).click()
    await page.getByRole('table', { name: 'Stock alerts' }).waitFor()
    await page
      .getByRole('searchbox', { name: 'Search stock alerts' })
      .fill('Evidence Film')
    await page.getByText('Evidence Film', { exact: true }).waitFor()
    assert.equal(
      await page
        .getByRole('table', { name: 'Stock alerts' })
        .getByRole('row')
        .count(),
      2,
    )
    for (const viewport of [
      { width: 390, height: 844 },
      { width: 360, height: 800 },
    ]) {
      await page.setViewportSize(viewport)
      assert(
        await page.evaluate(
          () => document.documentElement.scrollWidth === window.innerWidth,
        ),
      )
      await page
        .getByLabel('Viewer module', { exact: true })
        .selectOption('overview')
      await page
        .getByRole('heading', { name: 'Overview', exact: true })
        .waitFor()
      assert(
        await page.evaluate(
          () => document.documentElement.scrollWidth === window.innerWidth,
        ),
      )
    }
    await page.setViewportSize({ width: 1280, height: 900 })
    await page.getByRole('button', { name: 'Customers', exact: true }).click()
    await page.getByLabel('Region', { exact: true }).selectOption('east')
    await page
      .getByRole('button', { name: 'Evidence Alpha', exact: true })
      .click()
    await page
      .getByRole('heading', { name: 'Evidence Alpha', exact: true })
      .waitFor()
    await page.getByLabel('Period', { exact: true }).selectOption('toCurrent')
    await page
      .getByText('NPR 500.00 due · NPR 0.00 advance', { exact: true })
      .waitFor()
    await page.getByRole('button', { name: 'Branches', exact: true }).click()
    await page.getByText('Evidence West counter', { exact: true }).waitFor()
    await page.getByRole('button', { name: 'Catalogue', exact: true }).click()
    await page
      .getByRole('button', { name: '=M12E literal', exact: true })
      .click()
    const productPhoto = page.getByRole('img', {
      name: 'Article photograph from the loaded export',
    })
    await productPhoto.waitFor()
    assert(
      await productPhoto.evaluate(async (image) => {
        await image.decode()
        return image.naturalWidth > 0
      }),
    )
    await page.getByRole('button', { name: 'Overview', exact: true }).click()
    await page.getByLabel('Period', { exact: true }).selectOption('range')
    await page.getByLabel('From', { exact: true }).fill('2083-04-05')
    await page.getByLabel('Through', { exact: true }).fill('2083-04-08')
    await page.getByRole('button', { name: 'Apply period' }).click()
    await page.getByText('NPR −100.00', { exact: true }).waitFor()
    await page.getByRole('button', { name: 'Reports', exact: true }).click()
    await page.getByRole('table', { name: 'Report results' }).waitFor()
    await page
      .getByRole('button', { name: 'Regional balances', exact: true })
      .click()
    await page.getByText('East', { exact: true }).waitFor()
    await page.setViewportSize({ width: 390, height: 844 })
    assert(
      await page.evaluate(
        () => document.documentElement.scrollWidth === window.innerWidth,
      ),
    )
    await page.evaluate(() =>
      navigator.serviceWorker.ready.then(() => undefined),
    )
    const sizes = await page.evaluate(async () => ({
      local: localStorage.length,
      session: sessionStorage.length,
      indexed: (await indexedDB.databases()).length,
      cache: (await caches.keys()).length,
      serviceWorkers: (await navigator.serviceWorker.getRegistrations()).length,
    }))
    assert.deepEqual(sizes, {
      local: 1,
      session: 0,
      indexed: 0,
      cache: 1,
      serviceWorkers: 1,
    })
    assert(
      requests.every(
        ([method, dest, body]) =>
          method === 'GET' && new URL(dest).origin === url && body === null,
      ),
      JSON.stringify(requests),
    )
    assert(requests.some(([, dest]) => dest.endsWith('.wasm')))
    assert(!requests.some(([, dest]) => dest.includes('opfs')))
    assert.deepEqual(errors, [])
    let largerWorkbook
    if (process.env.GLF_M13_PERF_WORKBOOK) {
      await page.evaluate(() => {
        let last = performance.now()
        const sample = { ticks: 0, gap: 0, timer: 0 }
        sample.timer = setInterval(() => {
          const now = performance.now()
          sample.ticks++
          sample.gap = Math.max(sample.gap, now - last)
          last = now
        }, 16)
        window.viewerTiming = sample
      })
      const start = performance.now()
      await input.setInputFiles(process.env.GLF_M13_PERF_WORKBOOK)
      await page
        .getByRole('button', { name: 'Excel · Revision 6735' })
        .waitFor()
      const timer = await page.evaluate(() => {
        const { timer, ticks, gap } = window.viewerTiming
        clearInterval(timer)
        delete window.viewerTiming
        return { ticks, maxGapMs: Math.round(gap) }
      })
      largerWorkbook = {
        elapsedMs: Math.round(performance.now() - start),
        ...timer,
      }
    }

    await page.getByLabel('Viewer module', { exact: true }).selectOption('data')
    await page.getByRole('region', { name: 'Loaded export' }).waitFor()
    await page.getByText(/The data may be outdated/).waitFor()
    const clear = page.getByRole('button', { name: 'Clear data' })
    await clear.focus()
    await page.keyboard.press('Enter')
    await page
      .getByRole('region', { name: 'Loaded export' })
      .waitFor({ state: 'hidden' })
    console.log(
      JSON.stringify(
        {
          browser: 'Chromium',
          xlsxMs,
          sqliteMs,
          storage: sizes,
          largerWorkbook,
          requests: requests.map(([method, dest]) => [
            method,
            dest.startsWith('blob:')
              ? 'blob:local-photo'
              : new URL(dest).pathname,
          ]),
        },
        null,
        2,
      ),
    )
  } finally {
    await context.close()
    await rm(profile, { recursive: true })
  }
}
main().catch((error) => {
  console.error(error)
  process.exitCode = 1
})
