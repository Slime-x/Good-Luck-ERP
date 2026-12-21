import { invoke } from '@tauri-apps/api/core'
import type { DocumentLayout } from './layout'
import { encodeReport } from './render'

export type EncodeRequest = { layout: DocumentLayout; format: 'pdf' | 'png' }
export type EncodeResult = { pages: string[] } | { error: string }

export async function encodeInWorker(input: EncodeRequest) {
  const worker = new Worker(new URL('./encode-worker.ts', import.meta.url), {
    type: 'module',
  })
  try {
    return await new Promise<string[]>((resolve, reject) => {
      worker.onmessage = ({ data }: MessageEvent<EncodeResult>) => {
        if ('pages' in data) resolve(data.pages)
        else reject(new Error(data.error))
      }
      worker.onerror = (event) => {
        event.preventDefault()
        reject(new Error('The report encoder could not start.'))
      }
      worker.onmessageerror = () =>
        reject(new Error('The report encoder returned an unreadable result.'))
      worker.postMessage(input)
    })
  } finally {
    worker.terminate()
  }
}

export async function exportReport(
  layout: DocumentLayout,
  format: 'pdf' | 'png',
) {
  let pages: string[]
  try {
    pages = await encodeInWorker({ layout, format })
  } catch {
    pages = await encodeReport(layout, format)
  }
  return invoke<{ directory: string; files: string[] }>('save_report_files', {
    input: { format, pages },
  })
}
