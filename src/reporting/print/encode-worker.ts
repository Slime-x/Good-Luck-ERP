import type { EncodeRequest, EncodeResult } from './files'
import { encodeReport } from './render'

self.onmessage = async ({ data }: MessageEvent<EncodeRequest>) => {
  let result: EncodeResult
  try {
    result = { pages: await encodeReport(data.layout, data.format) }
  } catch (cause) {
    result = {
      error: cause instanceof Error ? cause.message : 'Report encoding failed.',
    }
  }
  self.postMessage(result)
}
