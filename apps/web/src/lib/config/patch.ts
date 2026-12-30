import type { Config, ConfigPatch, LocalVolumeConfig, S3BackendConfig } from '../client'

/** What DSOT shows instead of a secret. */
export const HIDDEN = ['***', '[REDACTED]']

/** Settings that may be missing: empty text removes them. */
const OPTIONAL = new Set([
  'log.file',
  'musicbrainz.contact',
  'musicbrainz.base_url',
  'catalog.deezer.base_url',
  'catalog.discogs.base_url',
  'catalog.discogs.token',
  'github.token',
  'github.base_url',
  'http.web_dir',
  'http.web_release_url',
])
const OPTIONAL_S3 = new Set(['endpoint', 'prefix', 'access_key_id', 'secret_access_key'])

type Tree = Record<string, unknown>

const isTree = (value: unknown): value is Tree =>
  typeof value === 'object' && value !== null && !Array.isArray(value)

/** The settings of `after` that are not those of `before`. */
function changes(before: Tree, after: Tree, isOptional: (path: string) => boolean, at = ''): Tree {
  const patch: Tree = {}
  for (const [name, value] of Object.entries(after)) {
    const old = before[name]
    const path = at + name
    if (isTree(value)) {
      const inner = changes(isTree(old) ? old : {}, value, isOptional, `${path}.`)
      if (Object.keys(inner).length > 0) patch[name] = inner
      continue
    }
    if (typeof value === 'string' && HIDDEN.includes(value)) continue
    const next = isOptional(path) && isBlank(value) ? null : value
    if (JSON.stringify(next) !== JSON.stringify(old ?? null)) patch[name] = next
  }
  return patch
}

const isBlank = (value: unknown) => typeof value === 'string' && value.trim() === ''

type Volumes = Record<string, LocalVolumeConfig> | Record<string, S3BackendConfig>

function volumeChanges(before: Volumes, after: Volumes, isOptional: (path: string) => boolean) {
  const changed: Record<string, Tree> = {}
  for (const [name, volume] of Object.entries(after)) {
    const old = before[name] as Tree | undefined
    const patch = changes(old ?? {}, volume as unknown as Tree, isOptional)
    if (old === undefined || Object.keys(patch).length > 0) changed[name] = patch
  }
  const removed = Object.keys(before).filter((name) => !(name in after))
  return { changed, removed }
}

/**
 * The smallest patch that turns `before` into `after`. Settings that were not
 * touched stay as they are in the file, and hidden secrets are never sent.
 */
export function configPatch(before: Config, after: Config): ConfigPatch {
  const { storage: oldStorage, ...oldRest } = before
  const { storage, ...rest } = after
  const patch = changes(oldRest, rest, (path) => OPTIONAL.has(path)) as ConfigPatch

  const { local: oldLocal, s3: oldS3, ...oldCache } = oldStorage
  const { local, s3, ...cache } = storage
  const locals = volumeChanges(oldLocal, local, () => false)
  const buckets = volumeChanges(oldS3, s3, (path) => OPTIONAL_S3.has(path))
  const storagePatch: NonNullable<ConfigPatch['storage']> = {
    ...changes(oldCache, cache, () => false),
    ...(Object.keys(locals.changed).length > 0 && { local: locals.changed }),
    ...(Object.keys(buckets.changed).length > 0 && { s3: buckets.changed }),
    ...(locals.removed.length > 0 && { remove_local: locals.removed }),
    ...(buckets.removed.length > 0 && { remove_s3: buckets.removed }),
  }
  if (Object.keys(storagePatch).length > 0) patch.storage = storagePatch
  return patch
}

export const isEmpty = (patch: ConfigPatch): boolean => Object.keys(patch).length === 0
