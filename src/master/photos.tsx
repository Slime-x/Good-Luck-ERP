import { Image as ImageIcon } from 'lucide-react'
import { useEffect, useRef, useState } from 'react'
import { master, type MasterWrite } from '../native/master'
import { Field, Text } from './ui'

const limit = 8 * 1024 * 1024
type PhotoChange = Extract<
  MasterWrite['change'],
  { operation: 'create' }
>['photo']

function fromBase64(value: string) {
  return Uint8Array.from(atob(value), (character) => character.charCodeAt(0))
}

export function Photo({ id, alt }: { id?: string; alt: string }) {
  const mount = useRef<HTMLDivElement>(null)
  const [visible, setVisible] = useState(false)
  const [result, setResult] = useState<{ id: string; url?: string }>()
  useEffect(() => {
    const node = mount.current
    if (!id || !node || visible) return
    if (!('IntersectionObserver' in window)) {
      const frame = requestAnimationFrame(() => setVisible(true))
      return () => cancelAnimationFrame(frame)
    }
    const observer = new IntersectionObserver(
      (entries) => {
        if (entries.some((entry) => entry.isIntersecting)) setVisible(true)
      },
      { rootMargin: '120px' },
    )
    observer.observe(node)
    return () => observer.disconnect()
  }, [id, visible])

  useEffect(() => {
    if (!id || !visible) return
    let active = true
    let url: string | undefined
    void master
      .photo(id)
      .then(({ pngBase64 }) => {
        if (!active) return
        url = URL.createObjectURL(
          new Blob([fromBase64(pngBase64)], { type: 'image/png' }),
        )
        setResult({ id, url })
      })
      .catch(() => {
        if (active) setResult({ id })
      })
    return () => {
      active = false
      if (url) URL.revokeObjectURL(url)
    }
  }, [id, visible])

  const url = result?.id === id ? result?.url : undefined
  return (
    <div
      ref={mount}
      className="grid aspect-[4/3] place-items-center overflow-hidden bg-sidebar text-muted-foreground"
    >
      {url ? (
        <img
          key={url}
          src={url}
          alt={alt}
          className="h-full w-full object-contain"
          onError={() => {
            if (id) setResult({ id })
          }}
        />
      ) : (
        <span className="flex items-center gap-2 text-xs">
          <ImageIcon size={16} aria-hidden="true" />
          {!id
            ? 'No photo'
            : result?.id === id
              ? 'Photo unavailable'
              : 'Loading photo…'}
        </span>
      )}
    </div>
  )
}

export function PhotoFields({ current }: { current?: string }) {
  return (
    <div className="grid gap-2">
      <Field label={current ? 'Replace photograph' : 'Photograph'}>
        <Text type="file" name="picture" accept="image/png,image/jpeg" />
      </Field>
      <p className="text-xs text-muted-foreground">PNG or JPEG, up to 8 MiB.</p>
      {current && (
        <label className="flex items-center gap-2 text-sm">
          <input type="checkbox" name="removePhoto" /> Remove current photograph
        </label>
      )}
    </div>
  )
}

function encode(buffer: ArrayBuffer) {
  const bytes = new Uint8Array(buffer)
  const chunks: string[] = []
  for (let start = 0; start < bytes.length; start += 8192) {
    chunks.push(String.fromCharCode(...bytes.subarray(start, start + 8192)))
  }
  return btoa(chunks.join(''))
}

function checkDimensions(width: number, height: number) {
  if (
    !width ||
    !height ||
    width > 4096 ||
    height > 4096 ||
    width * height > 8_000_000
  ) {
    throw new Error(
      'Use at most 4096 pixels per side and 8 million total pixels.',
    )
  }
}

function checkJpegFrame(bytes: ArrayBuffer) {
  const data = new DataView(bytes)
  let offset = 2
  while (offset + 4 <= data.byteLength && data.getUint8(offset++) === 255) {
    while (offset < data.byteLength && data.getUint8(offset) === 255) offset++
    if (offset + 3 > data.byteLength) break
    const marker = data.getUint8(offset++)
    if (marker === 0xda || marker === 0xd9) break
    const length = data.getUint16(offset)
    if (length < 2 || offset + length > data.byteLength) break
    if (marker === 0xc0 || marker === 0xc1 || marker === 0xc2) {
      if (length < 8) break
      checkDimensions(data.getUint16(offset + 5), data.getUint16(offset + 3))
      return
    }
    offset += length
  }
  throw new Error('This JPEG frame could not be read.')
}

export async function readPhoto(form: FormData): Promise<PhotoChange> {
  const file = form.get('picture')
  if (!(file instanceof File) || !file.name)
    return form.has('removePhoto') ? { operation: 'remove' } : undefined
  if (form.has('removePhoto'))
    throw new Error(
      'Choose a replacement photograph or remove the current photograph.',
    )
  if (!file.size) throw new Error('The selected photograph is empty.')
  if (file.size > limit)
    throw new Error('Choose a photograph of at most 8 MiB.')
  const header = new Uint8Array(await file.slice(0, 8).arrayBuffer())
  const png = [137, 80, 78, 71, 13, 10, 26, 10].every(
    (byte, i) => header[i] === byte,
  )
  if (png)
    return { operation: 'replace', pngBase64: encode(await file.arrayBuffer()) }
  if (header[0] !== 255 || header[1] !== 216 || header[2] !== 255)
    throw new Error('Choose a PNG or JPEG photograph.')
  const jpeg = await file.arrayBuffer()
  checkJpegFrame(jpeg)
  const url = URL.createObjectURL(new Blob([jpeg], { type: 'image/jpeg' }))
  try {
    const image = new Image()
    await new Promise<void>((resolve, reject) => {
      image.onload = () => resolve()
      image.onerror = () => reject(new Error('This JPEG could not be read.'))
      image.src = url
    })
    const { naturalWidth: width, naturalHeight: height } = image
    checkDimensions(width, height)
    const canvas = document.createElement('canvas')
    canvas.width = width
    canvas.height = height
    const context = canvas.getContext('2d')
    if (!context) throw new Error('The photograph could not be converted.')
    context.drawImage(image, 0, 0)
    const blob = await new Promise<Blob | null>((resolve) =>
      canvas.toBlob(resolve, 'image/png'),
    )
    if (!blob || blob.size > limit)
      throw new Error(
        'The converted photograph exceeds 8 MiB. Choose a smaller image.',
      )
    return { operation: 'replace', pngBase64: encode(await blob.arrayBuffer()) }
  } finally {
    URL.revokeObjectURL(url)
  }
}
