import './styles.css'
import { StrictMode } from 'react'
import { createRoot } from 'react-dom/client'
import { App } from './workspace/app'
import { getInitialTheme } from './workspace/preferences'

const theme = getInitialTheme()
document.documentElement.dataset.theme = theme
const root = document.getElementById('root')
if (!root) throw new Error('Missing application root')

createRoot(root).render(
  <StrictMode>
    <App initialTheme={theme} />
  </StrictMode>,
)
