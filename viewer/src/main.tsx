import { useEffect, useRef, useState } from 'react'
import type { ChangeEvent } from 'react'
import { createRoot } from 'react-dom/client'
import {
  ArrowRight,
  Database,
  BookOpen,
  Boxes,
  Factory,
  Truck,
  Users,
  FileSpreadsheet,
  LayoutDashboard,
  Moon,
  ShieldCheck,
  Sun,
  TriangleAlert,
} from 'lucide-react'
import { DatasetLoader } from './loader'
import { Alerts } from './overview'
import { useOffline } from './offline'
import { OverviewReport, ReportModuleView } from './report-ui'
import type { Calendar } from './report-query'
import type { LoadedDataset } from './protocol'
import { asIssue, type ImportIssue } from './validation'
import './style.css'

const themeKey = 'glf-viewer-theme'
type Theme = 'light' | 'dark'
const modules = [
  { id: 'overview', title: 'Overview', icon: LayoutDashboard },
  { id: 'customers', title: 'Customers', icon: Users },
  { id: 'catalogue', title: 'Catalogue', icon: Boxes },
  { id: 'production', title: 'Production & wages', icon: Factory },
  { id: 'suppliers', title: 'Suppliers & materials', icon: Truck },
  { id: 'reports', title: 'Reports', icon: BookOpen },
  { id: 'alerts', title: 'Stock alerts', icon: TriangleAlert },
  { id: 'data', title: 'Data', icon: Database },
] as const
type Area = (typeof modules)[number]['id']

function readTheme(): Theme {
  try {
    const preference = localStorage.getItem(themeKey)
    if (preference === 'light' || preference === 'dark') return preference
  } catch {
    /* Theme storage can be disabled by the browser. */
  }
  return matchMedia('(prefers-color-scheme: dark)').matches ? 'dark' : 'light'
}

function Snapshot({ dataset }: { dataset: LoadedDataset }) {
  const m = dataset.metadata
  return (
    <section aria-label="Loaded export" className="snapshot panel">
      <h2>Loaded export</h2>
      <dl>
        <div>
          <dt>File type</dt>
          <dd>{m.source === 'xlsx' ? 'Excel' : 'SQLite'}</dd>
        </div>
        <div>
          <dt>Dataset revision</dt>
          <dd>{m.revision.toString()}</dd>
        </div>
        <div>
          <dt>Restore generation</dt>
          <dd>{m.restoreGeneration?.toString() ?? 'Unavailable'}</dd>
        </div>
        <div>
          <dt>Export time (UTC)</dt>
          <dd>
            {m.generatedAtUtc ? (
              <time dateTime={m.generatedAtUtc}>
                {m.generatedAtUtc.replace('T', ' ').replace('Z', '')}
              </time>
            ) : (
              'Unavailable'
            )}
          </dd>
        </div>
      </dl>
      <p>
        The data may be outdated. Open a newer export to see recent desktop
        changes.
      </p>
      {m.warnings.map((warning) => (
        <p className="muted" key={warning}>
          {warning}
        </p>
      ))}
    </section>
  )
}

function Viewer() {
  const offline = useOffline()
  const [loader] = useState(() => new DatasetLoader())
  const [theme, setTheme] = useState(readTheme)
  const [calendar, setCalendar] = useState<Calendar>('bs')
  const [area, setArea] = useState<Area>('overview')
  const [dataset, setDataset] = useState<LoadedDataset>()
  const [issue, setIssue] = useState<ImportIssue>()
  const [busy, setBusy] = useState(false)
  const [generation, setGeneration] = useState(0)
  const attempt = useRef(0)
  const excel = useRef<HTMLInputElement>(null)
  const sqlite = useRef<HTMLInputElement>(null)
  const replacement = useRef<HTMLInputElement>(null)
  const heading = useRef<HTMLHeadingElement>(null)
  const openExcel = useRef<HTMLButtonElement>(null)

  useEffect(
    () => () => {
      attempt.current++
      loader.clear()
    },
    [loader],
  )
  useEffect(() => {
    document.documentElement.dataset.theme = theme
  }, [theme])

  function changeTheme() {
    const next = theme === 'light' ? 'dark' : 'light'
    setTheme(next)
    try {
      localStorage.setItem(themeKey, next)
    } catch {
      /* The theme still applies in memory. */
    }
  }

  async function onPick(event: ChangeEvent<HTMLInputElement>) {
    const file = event.currentTarget.files?.[0]
    event.currentTarget.value = ''
    if (!file) return
    const id = ++attempt.current
    setBusy(true)
    setIssue(undefined)
    try {
      const result = await loader.load(file)
      if (attempt.current === id) {
        setDataset(result)
        setGeneration(id)
        setArea('overview')
        requestAnimationFrame(() => heading.current?.focus())
      }
    } catch (failure) {
      if (attempt.current === id) setIssue(asIssue(failure))
    } finally {
      if (attempt.current === id) setBusy(false)
    }
  }

  function clear() {
    attempt.current++
    loader.clear()
    setDataset(undefined)
    setIssue(undefined)
    setBusy(false)
    requestAnimationFrame(() => openExcel.current?.focus())
  }

  function navigate(next: Area) {
    setArea(next)
    requestAnimationFrame(() => heading.current?.focus())
  }

  const themeButton = (
    <button
      className="theme icon-button"
      type="button"
      aria-label={theme === 'light' ? 'Use dark theme' : 'Use light theme'}
      onClick={changeTheme}
    >
      {theme === 'light' ? <Moon size={18} /> : <Sun size={18} />}
    </button>
  )
  const status = (
    <>
      <div role="status">
        {busy ? (
          'Validating export…'
        ) : dataset ? (
          <span className="sr-only">Export ready.</span>
        ) : (
          ''
        )}
      </div>
      {issue && (
        <p
          className="notice"
          role={issue.code === 'cancelled' ? 'status' : 'alert'}
        >
          {issue.message}
          {issue.location && ` (${issue.location})`}
        </p>
      )}
      {busy && (
        <button type="button" onClick={() => loader.cancel()}>
          Cancel import
        </button>
      )}
    </>
  )
  const offlineMessage =
    offline === 'update'
      ? 'An app update is ready. Close all viewer tabs, then reopen the viewer and select your export again.'
      : offline === 'ready'
        ? 'Offline reopening is ready on this browser.'
        : offline === 'unavailable'
          ? 'Offline reopening is unavailable in this browser session.'
          : 'Preparing offline access…'
  const appStatus =
    offline === 'development' ? null : (
      <p className={offline === 'update' ? 'notice' : 'muted'} role="status">
        {offlineMessage}
      </p>
    )
  const brand = (
    <div className="brand">
      <span className="brand-icon" aria-hidden="true">
        GL
      </span>
      <div>
        <strong>Good Luck Footwear</strong>
        <small>ERP Viewer</small>
      </div>
    </div>
  )

  return (
    <>
      <input
        hidden
        ref={excel}
        aria-label="Excel workbook"
        type="file"
        accept=".xlsx"
        onChange={onPick}
      />
      <input
        hidden
        ref={sqlite}
        aria-label="SQLite transfer snapshot"
        type="file"
        accept=".sqlite,.sqlite3"
        onChange={onPick}
      />
      <input
        hidden
        ref={replacement}
        aria-label="Replace ERP export"
        type="file"
        accept=".xlsx,.sqlite,.sqlite3"
        onChange={onPick}
      />
      {dataset ? (
        <div className="workspace">
          <a className="skip-link" href="#content">
            Skip to main content
          </a>
          <aside className="sidebar">
            {brand}
            <nav aria-label="Viewer modules">
              {modules.map(({ id, title, icon: Icon }) => (
                <button
                  key={id}
                  type="button"
                  aria-current={area === id ? 'page' : undefined}
                  onClick={() => navigate(id)}
                >
                  <Icon size={18} aria-hidden="true" />
                  {title}
                </button>
              ))}
            </nav>
            <label className="mobile-module">
              Module
              <select
                aria-label="Viewer module"
                value={area}
                onChange={(event) => navigate(event.target.value as Area)}
              >
                {modules.map(({ id, title }) => (
                  <option key={id} value={id}>
                    {title}
                  </option>
                ))}
              </select>
            </label>
            <div className="sidebar-footer">
              <ShieldCheck size={16} /> Internal viewer
            </div>
          </aside>
          <div className="workspace-body">
            <header className="toolbar">
              <button
                className="snapshot-shortcut"
                type="button"
                onClick={() => navigate('data')}
              >
                <Database size={16} aria-hidden="true" />
                <span>
                  {dataset.metadata.source === 'xlsx' ? 'Excel' : 'SQLite'} ·
                  Revision {dataset.metadata.revision.toString()}
                </span>
              </button>
              <div className="actions">
                <label className="sr-only" htmlFor="report-calendar">
                  Display calendar
                </label>
                <select
                  id="report-calendar"
                  value={calendar}
                  onChange={(event) =>
                    setCalendar(event.target.value as Calendar)
                  }
                >
                  <option value="bs">BS</option>
                  <option value="ad">AD</option>
                </select>
                <button
                  type="button"
                  onClick={() => replacement.current?.click()}
                >
                  Replace file
                </button>
                {themeButton}
              </div>
            </header>
            <main id="content">
              <div className="content-heading">
                <h1 ref={heading} tabIndex={-1}>
                  {modules.find((module) => module.id === area)?.title}
                </h1>
              </div>
              {offline === 'update' && appStatus}
              {status}
              {area === 'overview' && (
                <OverviewReport
                  key={generation}
                  initial={dataset.totals}
                  loader={loader}
                  calendar={calendar}
                />
              )}
              {area !== 'overview' && area !== 'alerts' && area !== 'data' && (
                <ReportModuleView
                  key={`${area}:${generation}`}
                  module={area}
                  loader={loader}
                  calendar={calendar}
                />
              )}
              {area === 'alerts' && <Alerts key={generation} loader={loader} />}
              {area === 'data' && (
                <>
                  <Snapshot dataset={dataset} />
                  {offline !== 'update' && appStatus}
                  <div className="controls">
                    <button type="button" onClick={clear}>
                      Clear data
                    </button>
                  </div>
                </>
              )}
            </main>
          </div>
        </div>
      ) : (
        <div className="landing">
          <header>
            {brand}
            {themeButton}
          </header>
          <main className="import-page">
            <div className="import-heading">
              <h1>Open an ERP export</h1>
              <p>
                View your accounts, stock and production from a desktop ERP
                export.
              </p>
            </div>
            <div className="file-options">
              <button
                ref={openExcel}
                type="button"
                onClick={() => excel.current?.click()}
              >
                <span className="file-icon">
                  <FileSpreadsheet size={24} />
                </span>
                <strong>Open Excel file</strong>
                <small>.xlsx · ERP workbook formats 2 and 3</small>
                <ArrowRight
                  size={19}
                  className="file-arrow"
                  aria-hidden="true"
                />
              </button>
              <button type="button" onClick={() => sqlite.current?.click()}>
                <span className="file-icon">
                  <Database size={24} />
                </span>
                <strong>Open SQLite snapshot</strong>
                <small>.sqlite3 · ERP schemas 12 and 22</small>
                <ArrowRight
                  size={19}
                  className="file-arrow"
                  aria-hidden="true"
                />
              </button>
            </div>
            <div className="privacy">
              <ShieldCheck size={22} aria-hidden="true" />
              <div>
                <strong>Processed on this device</strong>
                <p>
                  Files stay on your device and the viewer clears business data
                  when you close or reload this page. Use exports created in
                  Data &amp; backups. The file limit is 48 MiB.
                </p>
              </div>
            </div>
            {status}
            {appStatus}
          </main>
        </div>
      )}
    </>
  )
}

createRoot(document.getElementById('root')!).render(<Viewer />)
