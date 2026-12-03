import { expect, it } from 'vitest'
import { readPhoto } from './photos'

it('submits PNG bytes and rejects unrelated bytes or a replacement combined with removal', async () => {
  const form = new FormData()
  const bytes = new Uint8Array([137, 80, 78, 71, 13, 10, 26, 10])
  form.set('picture', new File([bytes], 'synthetic.png'))
  await expect(readPhoto(form)).resolves.toEqual({
    operation: 'replace',
    pngBase64: 'iVBORw0KGgo=',
  })
  form.set('removePhoto', 'on')
  await expect(readPhoto(form)).rejects.toThrow(
    /replacement photograph or remove/,
  )
  form.delete('picture')
  await expect(readPhoto(form)).resolves.toEqual({ operation: 'remove' })
  form.delete('removePhoto')
  form.set(
    'picture',
    new File(['synthetic'], 'wrong.jpg', { type: 'image/jpeg' }),
  )
  await expect(readPhoto(form)).rejects.toThrow(/PNG or JPEG/)
})

it('rejects an oversized JPEG frame before invoking the browser decoder', async () => {
  const form = new FormData()
  const frame = new Uint8Array([255, 216, 255, 192, 0, 8, 8, 0, 1, 16, 1, 1])
  form.set('picture', new File([frame], 'synthetic.jpg'))
  await expect(readPhoto(form)).rejects.toThrow(/4096/)
})

it('rejects a selected empty photograph instead of silently saving or removing it', async () => {
  const form = new FormData()
  form.set('picture', new File([], 'empty.png', { type: 'image/png' }))
  await expect(readPhoto(form)).rejects.toThrow(/empty/i)
  form.set('picture', new File([], ''))
  await expect(readPhoto(form)).resolves.toBeUndefined()
})
