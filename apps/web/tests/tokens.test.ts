import { readFileSync } from 'node:fs'
import { expect, test } from 'vitest'

// @ts-expect-error a script without types
import { render } from '../scripts/tokens.mjs'

const read = (path: string) => readFileSync(path, 'utf8')
type Colors = Record<string, { $value: string }>
const tokens = JSON.parse(read('../../docs/design/tokens.json')) as {
  color: { dark: Colors; light: Colors }
  breakpoint: Record<string, { $value: string }>
}

test('tokens.css is up to date', () => {
  expect(read('src/styles/tokens.css')).toBe(render(tokens))
})

test('both themes have the same colors, and text can be read', () => {
  const { dark, light } = tokens.color
  expect(Object.keys(light)).toEqual(Object.keys(dark))
  for (const theme of [dark, light]) {
    const color = (name: string) => theme[name]?.$value ?? ''
    for (const text of [
      'textPrimary',
      'textSecondary',
      'accent',
      'success',
      'warning',
      'error',
      'info',
    ]) {
      for (const surface of ['bg', 'surface', 'surfaceElevated']) {
        const ratio = contrast(color(text), color(surface))
        expect(ratio, `${text} ${color(text)} on ${surface}`).toBeGreaterThanOrEqual(4.5)
      }
    }
    for (const button of ['accent', 'accentHover']) {
      expect(contrast(color('onAccent'), color(button))).toBeGreaterThanOrEqual(4.5)
    }
  }
})

test('the shell uses the breakpoints', () => {
  const shell = read('src/components/AppShell.svelte')
  for (const { $value } of Object.values(tokens.breakpoint).filter((value) => value.$value)) {
    expect(shell).toContain(`(max-width: ${Number.parseInt($value) - 1}px)`)
  }
})

function contrast(a: string, b: string): number {
  const [light = 0, dark = 0] = [luminance(a), luminance(b)].sort((x, y) => y - x)
  return (light + 0.05) / (dark + 0.05)
}

function luminance(hex: string): number {
  const [r = 0, g = 0, b = 0] = [1, 3, 5].map((at) => {
    const value = Number.parseInt(hex.slice(at, at + 2), 16) / 255
    return value <= 0.04045 ? value / 12.92 : ((value + 0.055) / 1.055) ** 2.4
  })
  return 0.2126 * r + 0.7152 * g + 0.0722 * b
}
