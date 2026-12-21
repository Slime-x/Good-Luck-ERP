import type { DocumentLayout, Orientation } from './layout'
import { layoutReport } from './layout'
import type { Printable } from './model'

const scale = 2
function context<T extends HTMLCanvasElement | OffscreenCanvas>(
  canvas: T,
  width: number,
  height: number,
) {
  canvas.width = Math.ceil(width * scale)
  canvas.height = Math.ceil(height * scale)
  const ctx = canvas.getContext('2d')
  if (!ctx) throw new Error('Report rendering is unavailable.')
  ctx.scale(scale, scale)
  return { canvas, ctx }
}

function font(size: number, bold: boolean) {
  return (bold ? 'bold ' : '') + size + 'px Arial, sans-serif'
}

export async function createLayout(
  model: Printable,
  orientation: Orientation,
  signal?: AbortSignal,
) {
  const { ctx } = context(document.createElement('canvas'), 1, 1)
  const measured = new Map<string, number>()
  let activeFont = ''
  return layoutReport(
    model,
    orientation,
    (text, size, bold) => {
      const style = font(size, bold)
      const key = style + '\n' + text
      const cached = measured.get(key)
      if (cached !== undefined) return cached
      if (style !== activeFont) {
        ctx.font = style
        activeFont = style
      }
      const width = ctx.measureText(text).width
      measured.set(key, width)
      return width
    },
    async () => {
      await new Promise((resolve) => window.setTimeout(resolve, 0))
      signal?.throwIfAborted()
    },
  )
}

function paintPage<T extends HTMLCanvasElement | OffscreenCanvas>(
  canvas: T,
  layout: DocumentLayout,
  index: number,
) {
  const page = layout.pages[index]
  if (!page) throw new Error('The report page is unavailable.')
  const { ctx } = context(canvas, layout.width, layout.height)
  ctx.fillStyle = '#ffffff'
  ctx.fillRect(0, 0, layout.width, layout.height)
  ctx.fillStyle = '#181818'
  for (const item of page.text) {
    ctx.font = font(item.size, item.bold)
    ctx.fillText(item.text, item.x, item.y)
  }
  ctx.strokeStyle = '#a5a5a5'
  ctx.lineWidth = 0.45
  ctx.beginPath()
  for (const rule of page.rules) {
    ctx.moveTo(rule.x, rule.y)
    ctx.lineTo(rule.x + rule.width, rule.y)
  }
  ctx.stroke()
  return canvas
}

export function renderPage(layout: DocumentLayout, index: number) {
  return paintPage(document.createElement('canvas'), layout, index)
}

function exportCanvas() {
  return typeof document === 'undefined'
    ? new OffscreenCanvas(1, 1)
    : document.createElement('canvas')
}

function pngBlob(canvas: HTMLCanvasElement | OffscreenCanvas): Promise<Blob> {
  if ('convertToBlob' in canvas)
    return canvas.convertToBlob({ type: 'image/png' })
  return new Promise((resolve, reject) =>
    canvas.toBlob(
      (blob) =>
        blob ? resolve(blob) : reject(new Error('PNG generation failed.')),
      'image/png',
    ),
  )
}

async function pdfBlob(layout: DocumentLayout) {
  const { jsPDF } = await import('jspdf')
  const pdf = new jsPDF({
    format: 'a4',
    unit: 'pt',
    orientation: layout.orientation,
    compress: true,
  })
  pdf.setProperties({
    title: 'Good Luck Footwear Udhyog report',
    creator: 'Good Luck Footwear ERP',
  })
  for (const [index, page] of layout.pages.entries()) {
    if (typeof window !== 'undefined' && index % 2 === 0)
      await new Promise((resolve) => window.setTimeout(resolve, 0))
    if (index) pdf.addPage('a4', layout.orientation)
    pdf.setDrawColor(165)
    pdf.setLineWidth(0.45)
    for (const rule of page.rules)
      pdf.line(rule.x, rule.y, rule.x + rule.width, rule.y)
    for (const item of page.text) {
      if (/^[ -~]*$/.test(item.text)) {
        pdf.setFont('helvetica', item.bold ? 'bold' : 'normal')
        pdf.setFontSize(item.size)
        pdf.text(item.text, item.x, item.y)
      } else {
        // The WebView shapes Unicode runs with its installed fallback fonts.
        const { ctx, canvas } = context(
          exportCanvas(),
          layout.width - item.x - 20,
          item.size + 8,
        )
        ctx.fillStyle = '#181818'
        ctx.font = font(item.size, item.bold)
        ctx.fillText(item.text, 0, item.size + 1)
        pdf.addImage(
          new Uint8Array(await (await pngBlob(canvas)).arrayBuffer()),
          'PNG',
          item.x,
          item.y - item.size - 1,
          canvas.width / scale,
          canvas.height / scale,
        )
      }
    }
  }
  return pdf.output('blob')
}

async function base64(blob: Blob) {
  const bytes = new Uint8Array(await blob.arrayBuffer())
  let text = ''
  for (let offset = 0; offset < bytes.length; offset += 8192)
    text += String.fromCharCode(...bytes.subarray(offset, offset + 8192))
  return btoa(text)
}

export async function encodeReport(
  layout: DocumentLayout,
  format: 'pdf' | 'png',
) {
  if (format === 'pdf') return [await base64(await pdfBlob(layout))]
  const pages = []
  const canvas = exportCanvas()
  for (let index = 0; index < layout.pages.length; index++) {
    pages.push(await base64(await pngBlob(paintPage(canvas, layout, index))))
  }
  return pages
}
