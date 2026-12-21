import { printContent, type Printable } from './model'

export type Orientation = 'portrait' | 'landscape'
type TextOp = {
  text: string
  x: number
  y: number
  size: number
  bold: boolean
}
type Rule = { x: number; y: number; width: number }
type Page = { text: TextOp[]; rules: Rule[] }
export type DocumentLayout = {
  width: number
  height: number
  orientation: Orientation
  pages: Page[]
}
type Measure = (text: string, size: number, bold: boolean) => number

const margin = 32
const fontSize = 9
const lineHeight = 12
const padding = 5
const rowPadding = 3
const graphemes = new Intl.Segmenter(undefined, { granularity: 'grapheme' })

export function wrap(
  text: string,
  width: number,
  size: number,
  bold: boolean,
  measure: Measure,
) {
  const result: string[] = []
  let line = ''
  for (const word of text.trim().split(/\s+/)) {
    const next = line ? line + ' ' + word : word
    if (measure(next, size, bold) <= width) {
      line = next
      continue
    }
    if (line) result.push(line)
    line = ''
    for (const { segment: char } of graphemes.segment(word)) {
      if (line && measure(line + char, size, bold) > width) {
        result.push(line)
        line = ''
      }
      line += char
    }
  }
  result.push(line)
  return result
}

export async function layoutReport(
  report: Printable,
  orientation: Orientation,
  measure: Measure,
  yieldToUI?: () => Promise<void>,
): Promise<DocumentLayout> {
  const content = printContent(report)
  const [width, height] =
    orientation === 'portrait' ? [595.28, 841.89] : [841.89, 595.28]
  const area = width - 2 * margin
  const weights = content.columns.map((label) =>
    /customer|supplier|location|article|quantity|item|activity|coverage/i.test(
      label,
    )
      ? 1.5
      : 1,
  )
  const weight = weights.reduce((a, b) => a + b, 0)
  const widths = weights.map((value) => (value / weight) * area)
  const right = width - margin
  const bottom = height - margin - 20
  const pages: Page[] = []
  const header = content.columns.map((column, index) =>
    wrap(column, (widths[index] ?? 0) - padding * 2, fontSize, true, measure),
  )
  let page: Page = { text: [], rules: [] }
  let y = 0
  function block(cells: string[][], bold: boolean) {
    let x = margin
    cells.forEach((cell, index) => {
      cell.forEach((text, line) =>
        page.text.push({
          text,
          x: x + padding,
          y: y + rowPadding + fontSize + line * lineHeight,
          size: fontSize,
          bold,
        }),
      )
      x += widths[index] ?? 0
    })
    y +=
      Math.max(1, ...cells.map((cell) => cell.length)) * lineHeight +
      rowPadding * 2
    page.rules.push({ x: margin, y, width: area })
  }
  function start() {
    page = { text: [], rules: [] }
    pages.push(page)
    y = margin + 14
    page.text.push({
      text: 'Good Luck Footwear Udhyog',
      x: margin,
      y,
      size: 16,
      bold: true,
    })
    y += 21
    for (const line of wrap(content.title, area, 12, true, measure)) {
      page.text.push({ text: line, x: margin, y, size: 12, bold: true })
      y += 15
    }
    for (const detail of content.details)
      for (const line of wrap(detail, area, fontSize, false, measure)) {
        page.text.push({
          text: line,
          x: margin,
          y,
          size: fontSize,
          bold: false,
        })
        y += lineHeight
      }
    y += 6
    page.rules.push({ x: margin, y, width: area })
    block(header, true)
    if (bottom - y < lineHeight + rowPadding * 2)
      throw new Error('The report heading is too long to fit on A4.')
  }
  start()
  const rowLines = Math.floor((bottom - y - rowPadding * 2) / lineHeight)
  for (const [index, row] of content.rows.entries()) {
    if (yieldToUI && index % 128 === 0) await yieldToUI()
    const cells = content.columns.map((_, i) =>
      wrap(
        row[i] ?? '',
        (widths[i] ?? 0) - padding * 2,
        fontSize,
        false,
        measure,
      ),
    )
    const lines = Math.max(...cells.map((cell) => cell.length))
    for (let offset = 0; offset < lines; offset += rowLines) {
      const chunk = cells.map((cell) => cell.slice(offset, offset + rowLines))
      const needed =
        Math.max(...chunk.map((cell) => cell.length)) * lineHeight +
        rowPadding * 2
      if (y + needed > bottom) start()
      block(chunk, false)
    }
  }
  if (!content.rows.length)
    page.text.push({
      text: 'No activity in this period',
      x: margin,
      y: y + 20,
      size: 10,
      bold: false,
    })
  pages.forEach((item, index) => {
    const footer = 'Page ' + (index + 1) + ' of ' + pages.length
    item.text.push({
      text: footer,
      x: right - measure(footer, fontSize, false),
      y: height - margin,
      size: fontSize,
      bold: false,
    })
  })
  return { width, height, orientation, pages }
}
