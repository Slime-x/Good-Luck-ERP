import './styles.css'
import { isTauri } from '@tauri-apps/api/core'
import { StrictMode } from 'react'
import { createRoot } from 'react-dom/client'
import { database, storageErrorMessage } from './native/database'
import { App } from './workspace/app'
import { getInitialTheme } from './workspace/preferences'

const theme = getInitialTheme()
document.documentElement.dataset.theme = theme
const root = document.getElementById('root')
if (!root) throw new Error('Missing application root')
const workspace = createRoot(root)

async function start() {
  try {
    if (isTauri()) await database.status()
    workspace.render(
      <StrictMode>
        <App initialTheme={theme} />
      </StrictMode>,
    )
  } catch (error) {
    workspace.render(
      <main className="min-h-screen bg-background p-8 text-foreground">
        <div
          className="mx-auto max-w-xl rounded-xl border border-border bg-card p-6"
          role="alert"
        >
          <h1 className="text-xl font-semibold">
            Unable to open the ERP database
          </h1>
          <p className="mt-2 text-sm text-muted-foreground">
            {storageErrorMessage(error)}
          </p>
        </div>
      </main>,
    )
  }
}

void start()
