export function fixed(value: bigint, digits: number) {
  const absolute = value < 0n ? -value : value
  const scale = 10n ** BigInt(digits)
  const whole = (absolute / scale).toLocaleString('en-GB')
  const decimal = digits
    ? '.' + (absolute % scale).toString().padStart(digits, '0')
    : ''
  return (value < 0n ? '−' : '') + whole + decimal
}

export const money = (value: bigint) => `NPR ${fixed(value, 2)}`
export const pairs = (value: bigint) => fixed(value, 0)
export const quantity = (value: bigint) => fixed(value, 6)

export function stockStatus(negative: boolean, low: boolean) {
  if (negative && low) return 'Negative stock · Below minimum'
  if (negative) return 'Negative stock'
  return low ? 'Below minimum' : 'In range'
}
