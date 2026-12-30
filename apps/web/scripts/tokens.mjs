// Turns docs/design/tokens.json into src/styles/tokens.css.
import { readFileSync, writeFileSync } from 'node:fs'
import { fileURLToPath } from 'node:url'

const source = new URL('../../../docs/design/tokens.json', import.meta.url)
const target = new URL('../src/styles/tokens.css', import.meta.url)

const kebab = (name) => name.replace(/[A-Z]/g, (letter) => `-${letter.toLowerCase()}`)
const quoted = (font) => (font.includes(' ') ? `'${font}'` : font)

function css(value) {
  if (Array.isArray(value)) return value.map(quoted).join(', ')
  if (typeof value === 'object') {
    return `${value.offsetX} ${value.offsetY} ${value.blur} ${value.spread} ${value.color}`
  }
  return value
}

function variables(prefix, group) {
  return Object.entries(group)
    .filter(([name]) => !name.startsWith('$'))
    .map(([name, token]) => `  --${prefix}-${kebab(name)}: ${css(token.$value)};`)
}

export function render(tokens) {
  const { dark, light } = tokens.color
  const shared = ['font', 'fontSize', 'space', 'radius', 'elevation'].flatMap((group) =>
    variables(kebab(group), tokens[group]),
  )
  const theme = (name, colors) => [`  color-scheme: ${name};`, ...variables('color', colors)]
  return [
    '/* Made from docs/design/tokens.json by `npm run tokens`. */',
    ':root,',
    "[data-theme='dark'] {",
    ...theme('dark', dark),
    '}',
    '',
    "[data-theme='light'] {",
    ...theme('light', light),
    '}',
    '',
    ':root {',
    ...shared,
    '}',
    '',
  ].join('\n')
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  writeFileSync(target, render(JSON.parse(readFileSync(source, 'utf8'))))
}
