const assert = require('node:assert/strict')
const { execFileSync } = require('node:child_process')
const { readFileSync } = require('node:fs')
const {
  mkdir,
  mkdtemp,
  readFile,
  readdir,
  rm,
  stat,
  writeFile,
} = require('node:fs/promises')
const { createServer } = require('node:http')
const { extname, join, resolve } = require('node:path')
const { chromium, firefox, webkit } = require('playwright-core')

const markup =
  '<img src="m13e-markup-canary"><script>/* viewer canary */</script>'
const stagePath = '/erp-viewer/'
const quote = (name) => ({ name, exact: true })
const button = (page, name) => page.getByRole('button', quote(name))
const heading = (page, name) => page.getByRole('heading', quote(name))
const table = (page) => page.getByRole('table', quote('Report results'))
const text = (page, value) => page.getByText(value, { exact: true })
const alert = (page) => page.getByRole('alert')

async function artifactPaths(fixture, revision) {
  const backups = join(fixture, 'backups')
  const images = (await readdir(backups)).filter(
    (name) =>
      name.startsWith(`erp-v0012-r${revision}-`) && name.endsWith('.sqlite3'),
  )
  assert.equal(images.length, 1)
  return {
    workbook: join(fixture, 'exports/good-luck-footwear.xlsx'),
    snapshot: join(backups, images[0]),
  }
}

async function hostBuild(trace, stage) {
  const dist = resolve(__dirname, '../dist')
  const worker = await readFile(join(dist, 'sw.js'), 'utf8')
  const allowed = JSON.parse(worker.split('\n')[1].split(' = ')[1])
  const bytes = Object.fromEntries(
    await Promise.all(
      [...allowed, 'sw.js'].map(async (name) => [
        name,
        await readFile(join(dist, name)),
      ]),
    ),
  )
  const headers = Object.fromEntries(
    (await readFile(join(dist, '_headers'), 'utf8'))
      .trimEnd()
      .split('\n')
      .slice(1)
      .map((line) => [
        line.slice(0, line.indexOf(':')).trim(),
        line.slice(line.indexOf(':') + 1).trim(),
      ]),
  )
  const contentTypes = {
    '.html': 'text/html',
    '.js': 'text/javascript',
    '.css': 'text/css',
    '.wasm': 'application/wasm',
    '.png': 'image/png',
    '.woff2': 'font/woff2',
    '.webmanifest': 'application/manifest+json',
  }
  const server = createServer((request, response) => {
    const path = new URL(request.url, 'http://localhost')
    const file = path.pathname.startsWith(stagePath)
      ? path.pathname.slice(stagePath.length) || 'index.html'
      : ''
    const content =
      Object.hasOwn(bytes, file) && !path.search ? bytes[file] : undefined
    trace.push({
      stage: stage.current,
      method: request.method,
      path: request.url,
      body: Number(request.headers['content-length'] || 0),
      status: content ? 200 : 404,
    })
    response.writeHead(content ? 200 : 404, {
      ...headers,
      'Content-Type': contentTypes[extname(file)] ?? 'text/plain',
    })
    response.end(content)
  })
  await new Promise((done, fail) => {
    server.once('error', fail)
    server.listen(0, '127.0.0.1', done)
  })
  return {
    server,
    url: `http://127.0.0.1:${server.address().port}${stagePath}`,
    allowed: allowed.map((path) => stagePath + path).sort(),
  }
}

async function browserStorage(page) {
  return page.evaluate(async () => {
    const keys = await caches.keys()
    return {
      local: Object.entries(localStorage),
      session: Object.entries(sessionStorage),
      cookies: document.cookie,
      indexed:
        typeof indexedDB.databases === 'function'
          ? await indexedDB.databases()
          : null,
      opfs: navigator.storage?.getDirectory
        ? await (async () => {
            const dir = await navigator.storage.getDirectory()
            const entries = []
            for await (const [key] of dir.entries()) entries.push(key)
            return entries
          })()
        : null,
      workers: (await navigator.serviceWorker.getRegistrations()).map(
        (item) => new URL(item.scope).pathname,
      ),
      caches: await Promise.all(
        keys.map(async (key) => ({
          key,
          paths: (await (await caches.open(key)).keys())
            .map((entry) => new URL(entry.url).pathname)
            .sort(),
        })),
      ),
    }
  })
}

async function expectMetrics(page) {
  const metrics = await page.locator('.metric').allTextContents()
  for (const [label, expected] of [
    ['Customer outstanding', 'NPR 360.00'],
    ['Supplier payable', 'NPR 50.00'],
    ['Dispatch revenue', 'NPR 2,190.00'],
    ['Sales-based estimated margin', 'NPR 302.50'],
    ['Known realised estimate', 'NPR 322.00'],
    ['Packing-adjusted known realised estimate', 'NPR 246.75'],
    ['Shoe production', '40 pairs'],
    ['Upper production', '40 pairs'],
    ['Negative finished stock', '1 variant'],
  ]) {
    assert(
      metrics.some((item) => item.includes(label + expected)),
      `${label} should be ${expected}`,
    )
  }
  await page.getByText(/NPR 60\.00 allocated cash.*1 returned pair/).waitFor()
}

async function period(page, values) {
  await page.getByLabel('Period', { exact: true }).selectOption(values.mode)
  if (values.input)
    await page
      .getByLabel('Date input calendar', { exact: true })
      .selectOption(values.input)
  if (values.from)
    await page.getByLabel('From', { exact: true }).fill(values.from)
  if (values.until)
    await page.getByLabel('Through', { exact: true }).fill(values.until)
  if (values.year)
    await page
      .getByLabel('Fiscal start year (BS)', { exact: true })
      .fill(values.year)
  await button(page, 'Apply period').click()
}

async function checkReports(page, type) {
  await expectMetrics(page)
  await period(page, { mode: 'range', from: '2083-04-05', until: '2083-04-08' })
  await text(page, 'NPR −100.00').waitFor()
  await text(page, 'NPR −28.00').first().waitFor()
  await period(page, {
    mode: 'range',
    input: 'ad',
    from: '2026-07-21',
    until: '2026-07-24',
  })
  await text(page, 'NPR −100.00').waitFor()
  await period(page, { mode: 'fiscalYear', year: '2083', until: '2026-08-20' })
  await text(page, 'NPR −103.25').waitFor()

  await button(page, 'Customers').click()
  await page.getByLabel('Region', { exact: true }).selectOption('east')
  await button(page, 'Evidence Alpha').click()
  await heading(page, 'Evidence Alpha').waitFor()
  await text(page, '000000971').waitFor()
  await page.getByLabel('Period', { exact: true }).selectOption('toCurrent')
  await text(page, 'NPR 500.00 due · NPR 0.00 advance').waitFor()
  await text(page, 'NPR 150.00 due · NPR 0.00 advance').first().waitFor()
  assert.equal(await table(page).locator('tbody tr').count(), 51)
  const alpha = await table(page).locator('tbody tr').allTextContents()
  assert(
    alpha.some((row) => /NPR 100\.00/.test(row)),
    'interim customer advance',
  )
  assert(
    alpha.some((row) => /Refund.*NPR 60\.00/.test(row)),
    'cash refund',
  )
  assert(
    alpha.some((row) => /Return.*NPR 200\.00/.test(row)),
    'return credit',
  )
  await button(page, 'Branches').click()
  await text(page, 'Evidence West counter').waitFor()
  assert.equal(await table(page).locator('tbody tr').count(), 2)

  await button(page, 'Suppliers & materials').click()
  await button(page, 'Evidence Supplies').click()
  await heading(page, 'Evidence Supplies').waitFor()
  const supplier = await table(page).locator('tbody tr').allTextContents()
  assert(
    supplier.some((row) => /NPR 150\.00/.test(row)),
    'interim supplier advance',
  )
  assert(
    supplier.some((row) => /Advance application/.test(row)),
    'supplier advance application',
  )
  await button(page, 'Purchases').click()
  await text(page, 'Evidence Tape').first().waitFor()
  await button(page, 'Back to list').click()
  await button(page, 'Material stock').click()
  await text(page, '−0.500001').waitFor()
  await text(page, '4.250000').waitFor()
  await text(page, 'Negative stock · Below minimum').waitFor()
  await button(page, 'Evidence Film').click()
  await text(page, 'Manual consumption').waitFor()

  await button(page, 'Production & wages').click()
  await text(page, 'Settled').first().waitFor()
  await text(page, 'Unpaid').first().waitFor()
  await button(page, 'Packing payments').click()
  await text(page, 'NPR 75.25').waitFor()
  assert.equal(await table(page).locator('tbody tr').count(), 1)

  await button(page, 'Catalogue').click()
  await text(page, 'NPR 90,071,992,547,409.93').first().waitFor()
  await button(page, '=M12E literal').click()
  await heading(page, '=M12E literal').waitFor()
  if (type === 'Excel') {
    await text(page, 'Photograph unavailable in this export.').waitFor()
  } else {
    const picture = page.getByRole(
      'img',
      quote('Article photograph from the loaded export'),
    )
    assert(
      await picture.evaluate(async (image) => {
        await image.decode()
        return image.naturalWidth > 0
      }),
    )
  }
  await button(page, 'Back to list').click()
  await button(page, 'Finished stock').click()
  await text(page, 'Negative stock').waitFor()
  const stock = await table(page).locator('tbody tr').allTextContents()
  assert(
    stock.some((row) => /M11E-901Ivory65354/.test(row)),
    'Ivory physical buckets',
  )
  await button(page, 'Reports').click()
  await button(page, 'Regional balances').click()
  await text(page, 'East').waitFor()
  const regions = await table(page).locator('tbody tr').allTextContents()
  assert.equal(regions.length, 4)
  for (const [name, due] of [
    ['East', '150.00'],
    ['West', '150.00'],
    ['NG', '60.00'],
    ['Others', '0.00'],
  ])
    assert(
      regions.some((row) => row.startsWith(name + 'NPR ' + due)),
      `${name} ${due}`,
    )
  return { alpha, supplier, stock, regions }
}

async function picked(page, path, type, revision = 101) {
  const selector =
    (await page.getByLabel('Replace ERP export').count()) &&
    (await page.getByRole('button', quote('Replace file')).isVisible())
      ? 'Replace ERP export'
      : type === 'Excel'
        ? 'Excel workbook'
        : 'SQLite transfer snapshot'
  await page.getByLabel(selector).setInputFiles(path)
  await button(page, `${type} · Revision ${revision}`).waitFor()
  await heading(page, 'Overview').waitFor()
}

function linuxMemory(profile) {
  const processes = execFileSync('ps', ['-eo', 'pid=,ppid=,args='], {
    encoding: 'utf8',
  })
    .split('\n')
    .map((line) => /^\s*(\d+)\s+(\d+)\s+(.+)$/.exec(line))
    .filter(Boolean)
  const pids = new Set(
    processes
      .filter(
        (row) =>
          row[3].includes(`--user-data-dir=${profile}`) &&
          !row[3].includes('--type='),
      )
      .map((row) => Number(row[1])),
  )
  for (let count = 0; count !== pids.size;) {
    count = pids.size
    for (const row of processes)
      if (pids.has(Number(row[2]))) pids.add(Number(row[1]))
  }
  let kib = 0,
    measured = 0
  for (const pid of pids) {
    try {
      const data = readFileSync(`/proc/${pid}/smaps_rollup`, 'utf8')
      const pss = /^Pss:\s+(\d+) kB/m.exec(data)
      if (pss) {
        kib += Number(pss[1])
        measured++
      }
    } catch {
      /* Browser children may exit between sampling and reading. */
    }
  }
  assert(
    pids.size && measured,
    'Linux PSS sampling requires access to the browser process tree',
  )
  return kib
}

async function performanceRun(page, path, kind, profile) {
  await page.evaluate(() => {
    let last = performance.now()
    const sample = { ticks: 0, gap: 0 }
    const timer = setInterval(() => {
      const now = performance.now()
      sample.ticks++
      sample.gap = Math.max(sample.gap, now - last)
      last = now
    }, 16)
    window.stopSample = () => {
      clearInterval(timer)
      return sample
    }
  })
  const baselineKiB = linuxMemory(profile)
  let peakKiB = baselineKiB
  let memorySamples = 0
  const sampler = setInterval(() => {
    peakKiB = Math.max(peakKiB, linuxMemory(profile))
    memorySamples++
  }, 100)
  const started = performance.now()
  try {
    await picked(page, path, kind, 6735)
    const ms = Math.round(performance.now() - started)
    const { ticks, gap } = await page.evaluate(() => window.stopSample())
    assert(
      ticks >= 3,
      'main page timer should keep ticking during large import',
    )
    await text(page, 'NPR 19,200.00').waitFor()
    return {
      bytes: (await stat(path)).size,
      ms,
      ticks,
      maxGapMs: Math.round(gap),
      baselineKiB,
      peakKiB: Math.max(peakKiB, linuxMemory(profile)),
      memorySamples,
    }
  } finally {
    clearInterval(sampler)
  }
}

async function run() {
  const [fixture, variants, evidence] = process.argv.slice(2)
  assert(
    fixture && variants && evidence,
    'usage: m13e-browser.cjs <native database directory> <negative fixtures directory> <evidence directory>',
  )
  const engine = process.env.GLF_M13_ENGINE || 'chromium'
  const driver = { chromium, firefox, webkit }[engine]
  assert(driver)
  const profile = await mkdtemp('/tmp/glf-m13e-browser-profile-')
  const stage = { current: 'initial' },
    network = [],
    serverRequests = [],
    errors = [],
    consoleErrors = []
  const review = { engine, cases: [], viewport: [], performance: {} }
  const app = await hostBuild(serverRequests, stage)
  const origin = new URL(app.url).origin
  const { workbook, snapshot } = await artifactPaths(fixture, 101)
  let context
  await mkdir(evidence, { recursive: true })
  try {
    context = await driver.launchPersistentContext(profile, {
      headless: true,
      viewport: { width: 1360, height: 920 },
      ...(engine === 'chromium'
        ? {
            executablePath: process.env.GLF_M13_CHROMIUM || '/usr/bin/chromium',
            args: [
              '--disable-background-networking',
              '--disable-component-update',
              '--no-first-run',
            ],
          }
        : {}),
    })
    review.browserVersion = context.browser()?.version() ?? null
    context.on('request', (request) => {
      network.push({
        stage: stage.current,
        method: request.method(),
        url: request.url(),
        body: request.postDataBuffer()?.byteLength ?? 0,
      })
    })
    context.on('page', (page) => {
      page.on('pageerror', (error) => errors.push(error.message))
      page.on('console', (message) => {
        if (message.type() === 'error') consoleErrors.push(message.text())
      })
    })
    const page = context.pages()[0]
    page.setDefaultTimeout(12000)
    page.on('pageerror', (error) => errors.push(error.message))
    page.on('console', (message) => {
      if (message.type() === 'error') consoleErrors.push(message.text())
    })
    const response = await page.goto(app.url)
    assert.match(
      response.headers()['content-security-policy'],
      /default-src 'none'.*'wasm-unsafe-eval'/,
    )
    review.csp = response.headers()['content-security-policy']
    await page
      .getByText('Offline reopening is ready on this browser.', { exact: true })
      .waitFor()
    await page.waitForFunction(
      () => navigator.serviceWorker.controller?.state === 'activated',
    )
    review.initialStorage = await browserStorage(page)

    stage.current = 'xlsx-and-reports'
    await picked(page, workbook, 'Excel')
    if (engine === 'chromium')
      await page.screenshot({ path: join(evidence, 'desktop-overview.png') })
    const xlsx = await checkReports(page, 'Excel')
    stage.current = 'sqlite-and-reports'
    await picked(page, snapshot, 'SQLite')
    assert.deepEqual(await checkReports(page, 'SQLite'), xlsx)
    review.cases.push(
      'Both formats match the cross-module reports and the independent expected values',
    )
    review.loadedStorage = await browserStorage(page)

    stage.current = 'phone-sized'
    for (const [name, width, height] of [
      ['iphone-13', 390, 844],
      ['android', 360, 800],
    ]) {
      await page.setViewportSize({ width, height })
      await page
        .getByLabel('Viewer module', { exact: true })
        .selectOption('overview')
      await heading(page, 'Overview').waitFor()
      assert(
        await page.evaluate(
          () => document.documentElement.scrollWidth === innerWidth,
        ),
        name + ' overview overflow',
      )
      await page
        .getByLabel('Viewer module', { exact: true })
        .selectOption('reports')
      await table(page).waitFor()
      assert(
        await page.evaluate(
          () => document.documentElement.scrollWidth === innerWidth,
        ),
        name + ' report overflow',
      )
      await page
        .getByRole('searchbox', quote('Search records'))
        .fill('Evidence Alpha')
      await table(page)
        .getByText('Evidence Alpha', { exact: true })
        .first()
        .waitFor()
      assert(
        await page
          .getByLabel('Viewer module', { exact: true })
          .evaluate((node) => node.getBoundingClientRect().height >= 44),
      )
      if (engine === 'chromium')
        await page.screenshot({
          path: join(evidence, `${name}-emulated-report.png`),
        })
      if (engine === 'webkit' && name === 'iphone-13')
        await page.screenshot({
          path: join(evidence, 'iphone-13-webkit-viewport.png'),
        })
      review.viewport.push({ name, width, height })
    }
    await page.setViewportSize({ width: 1360, height: 920 })

    if (engine === 'chromium') {
      stage.current = 'invalid-replacements'
      const rejected = [
        ['truncated.sqlite3', /SQLite page count does not match/],
        ['truncated.xlsx', /file could not be read/],
        ['unsupported.sqlite3', /snapshots using schema 12 or 22/],
        [
          'old-workbook.xlsx',
          /workbook format 2 \(schema 12\) and format 3 \(schema 22\)/,
        ],
        ['missing-sheet.xlsx', /relationships do not match/],
        ['missing-id.xlsx', /Missing required field id/],
        ['malformed-id.xlsx', /Invalid identifier in pan/],
        ['formula-cell.xlsx', /formula-free exports/],
        ['document-type.xlsx', /cannot declare a document type/],
        ['oversized.xlsx', /exceeds 48 MiB/],
        ['expands-over-limit.xlsx', /expands beyond 96 MiB/],
      ]
      for (const [file, message] of rejected) {
        await page
          .getByLabel('Replace ERP export')
          .setInputFiles(join(variants, file))
        await alert(page).filter({ hasText: message }).waitFor()
        await button(page, 'SQLite · Revision 101').waitFor()
        review.cases.push(file + ' rejected with previous dataset intact')
      }
      for (const [file, type] of [
        ['literal-markup.xlsx', 'Excel'],
        ['literal-markup.sqlite3', 'SQLite'],
      ]) {
        await picked(page, join(variants, file), type)
        await button(page, 'Catalogue').click()
        await button(page, markup).waitFor()
        assert.equal(
          await page.locator('img[src="m13e-markup-canary"]').count(),
          0,
        )
        assert.equal(
          await page
            .locator('script')
            .filter({ hasText: 'viewer canary' })
            .count(),
          0,
        )
        review.cases.push(file + ' displayed as literal text')
      }
      if (process.env.GLF_M13E_PERF_FIXTURE) {
        const large = await artifactPaths(
          process.env.GLF_M13E_PERF_FIXTURE,
          6735,
        )
        stage.current = 'cancellation'
        await page
          .getByLabel('Replace ERP export')
          .setInputFiles(large.workbook)
        await button(page, 'Cancel import').click()
        await text(page, 'Import cancelled.').waitFor()
        await button(page, 'SQLite · Revision 101').waitFor()
        review.cases.push('Cancellation kept revision 101 loaded')
        stage.current = 'large-workload'
        review.performance.xlsx = await performanceRun(
          page,
          large.workbook,
          'Excel',
          profile,
        )
        review.performance.sqlite = await performanceRun(
          page,
          large.snapshot,
          'SQLite',
          profile,
        )
        await button(page, 'Reports').click()
        await button(page, 'Customer ledger').click()
        await text(page, '1–100 of 5760').waitFor()
        const first = await table(page)
          .locator('tbody tr')
          .first()
          .textContent()
        await button(page, 'Next page').click()
        await text(page, '101–200 of 5760').waitFor()
        await page.waitForFunction(
          (prior) => document.querySelector('tbody tr')?.textContent !== prior,
          first,
        )
      }
    }

    if (engine === 'chromium') {
      stage.current = 'touch-emulation'
      const deviceBrowser = await driver.launch({
        headless: true,
        executablePath: process.env.GLF_M13_CHROMIUM || '/usr/bin/chromium',
      })
      try {
        const mobile = await deviceBrowser.newContext({
          viewport: { width: 360, height: 800 },
          isMobile: true,
          hasTouch: true,
        })
        mobile.on('request', (request) => {
          network.push({
            stage: stage.current,
            method: request.method(),
            url: request.url(),
            body: request.postDataBuffer()?.byteLength ?? 0,
          })
        })
        const phone = await mobile.newPage()
        phone.setDefaultTimeout(12000)
        await phone.goto(app.url)
        assert(await phone.evaluate(() => navigator.maxTouchPoints > 0))
        const chooser = phone.waitForEvent('filechooser')
        await phone.getByRole('button', { name: /Open Excel file/ }).tap()
        await (await chooser).setFiles(workbook)
        await button(phone, 'Excel · Revision 101').waitFor()
        await phone
          .getByLabel('Viewer module', { exact: true })
          .selectOption('reports')
        await table(phone).waitFor()
        await button(phone, 'Regional balances').tap()
        await text(phone, 'East').waitFor()
        assert(
          await phone.evaluate(
            () => document.documentElement.scrollWidth === innerWidth,
          ),
        )
        await phone.screenshot({
          path: join(evidence, 'android-touch-emulated.png'),
        })
        review.cases.push(
          'Touch-enabled phone emulation opened a file and switched reports',
        )
      } finally {
        await deviceBrowser.close()
      }
    }

    stage.current = 'clear-and-reopen'
    await button(page, 'Data').click()
    await button(page, 'Clear data').click()
    await heading(page, 'Open an ERP export').waitFor()
    await context.setOffline(true)
    // Close the listener as well as emulating offline. Browser-managed update
    // checks can bypass the emulation applied to normal page requests.
    await new Promise((done) => app.server.close(done))
    stage.current = 'offline'
    const offline = await context.newPage()
    offline.setDefaultTimeout(15000)
    await offline.goto(app.url)
    review.offlineNavigatorOnline = await offline.evaluate(
      () => navigator.onLine,
    )
    await heading(offline, 'Open an ERP export').waitFor()
    await text(offline, 'Offline reopening is ready on this browser.').waitFor()
    await picked(offline, workbook, 'Excel')
    await picked(offline, snapshot, 'SQLite')
    await expectMetrics(offline)
    await button(offline, 'Use dark theme').click()
    assert.equal(
      await offline.locator('html').getAttribute('data-theme'),
      'dark',
    )
    review.offlineStorage = await browserStorage(offline)
    assert.equal(
      serverRequests.filter((row) => row.stage === 'offline').length,
      0,
      'Reopening and importing offline must reach no HTTP endpoint',
    )
    assert.deepEqual(
      review.offlineStorage.caches.map((entry) => entry.paths),
      [app.allowed],
    )
    for (const storage of [
      review.initialStorage,
      review.loadedStorage,
      review.offlineStorage,
    ]) {
      assert(
        storage.local.every(
          ([key, value]) =>
            key === 'glf-viewer-theme' && ['light', 'dark'].includes(value),
        ),
      )
      assert.deepEqual(storage.session, [])
      assert.equal(storage.cookies, '')
      if (storage.indexed !== null) assert.deepEqual(storage.indexed, [])
      if (storage.opfs !== null) assert.deepEqual(storage.opfs, [])
    }
    assert(
      network.every(
        (row) =>
          row.method === 'GET' &&
          row.body === 0 &&
          new URL(row.url).origin === origin,
      ),
      JSON.stringify(network),
    )
    const allowed = new Set([...app.allowed, stagePath, stagePath + 'sw.js'])
    assert(
      serverRequests.every(
        (row) =>
          row.method === 'GET' &&
          row.body === 0 &&
          allowed.has(row.path) &&
          row.status === 200,
      ),
      JSON.stringify(serverRequests),
    )
    assert.deepEqual(errors, [])
    review.cases.push(
      'Offline reopen, both imports, both themes, clear, storage and request inspection',
    )
    review.passed = true
  } catch (error) {
    review.failure = error.message
    if (context?.pages()[0])
      await context
        .pages()[0]
        .screenshot({ path: join(evidence, `${engine}-failure.png`) })
        .catch(() => {})
    throw error
  } finally {
    await writeFile(
      join(evidence, `${engine}-evidence.json`),
      JSON.stringify(
        {
          ...review,
          app,
          server: undefined,
          network,
          serverRequests,
          errors,
          consoleErrors,
        },
        (key, value) => (key === 'server' ? undefined : value),
        2,
      ),
    )
    await context?.close()
    await rm(profile, { recursive: true })
    if (app.server.listening)
      await new Promise((done) => app.server.close(done))
  }
}
module.exports = { hostBuild, browserStorage, stagePath }

if (require.main === module)
  run().catch((error) => {
    console.error(error)
    process.exitCode = 1
  })
