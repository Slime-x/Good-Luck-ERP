import { readSnapshot } from './sqlite'
import { readWorkbook } from './xlsx'
import { projectDataset } from './reporting'
import { limits, requireValue } from './validation'

export async function importDataset(file: Blob) {
  requireValue(
    file.size <= limits.fileBytes,
    'too_large',
    'The file exceeds 48 MiB. Use a smaller ERP dataset or the desktop ERP.',
  )
  const header = new Uint8Array(await file.slice(0, 16).arrayBuffer())
  if (
    header[0] === 0x50 &&
    header[1] === 0x4b &&
    header[2] === 3 &&
    header[3] === 4
  ) {
    return projectDataset(await readWorkbook(file))
  }
  const magic = new TextDecoder().decode(header)
  requireValue(
    magic === 'SQLite format 3\0',
    'unsupported_file',
    'Select an original ERP Excel workbook or SQLite transfer snapshot.',
  )
  return projectDataset(await readSnapshot(file))
}
