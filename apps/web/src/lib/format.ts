export function duration(ms: number | null): string {
  if (ms === null) return '–'
  const seconds = Math.round(ms / 1000)
  const [hours, minutes] = [Math.floor(seconds / 3600), Math.floor(seconds / 60) % 60]
  const rest = String(seconds % 60).padStart(2, '0')
  return hours > 0 ? `${hours}:${String(minutes).padStart(2, '0')}:${rest}` : `${minutes}:${rest}`
}

/** Unlike `duration`, a second only counts once it is over. */
export const elapsed = (ms: number) => duration(Math.floor(ms / 1000) * 1000)

const UNITS = ['B', 'KiB', 'MiB', 'GiB', 'TiB']

export function bytes(count: number): string {
  let unit = 0
  while (count >= 1024 && unit < UNITS.length - 1) {
    count /= 1024
    unit += 1
  }
  return `${unit === 0 ? count : count.toFixed(1)} ${UNITS[unit]}`
}

export function plural(count: number, noun: string, many = `${noun}s`): string {
  return `${count} ${count === 1 ? noun : many}`
}

export function moment(ms: number | null, missing = 'never'): string {
  if (ms === null) return missing
  return new Date(ms).toLocaleString(undefined, { dateStyle: 'medium', timeStyle: 'short' })
}

const NAMES: Record<string, string> = {
  deezer: 'Deezer',
  musicbrainz: 'MusicBrainz',
  discogs: 'Discogs',
}

export function providerName(name: string): string {
  return NAMES[name] ?? name
}

/** `undefined` for text without content, to leave out optional fields. */
export function optional(text: string): string | undefined {
  return text.trim() || undefined
}
