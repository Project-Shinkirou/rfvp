// SPDX-License-Identifier: MPL-2.0
// Manager gives each Worker one file grant and one RFVP session.
function key(path) {
  const name = path.replaceAll('\\', '/').replace(/^(\.\/)+/, '')
  if (name.includes(':') || name.includes('\0') ||
      name.split('/').some(p => !p || p === '..' || p === '.'))
    throw Error('Invalid game path')
  return name.toLowerCase()
}

export function mount(host) {
  const files = new Map()
  const saves = new Map()
  const user = path => {
    const k = key(path)
    if (!k.startsWith('save/')) throw Error('Outside RFVP save grant')
    return k
  }
  for (const [id, path] of host.paths.entries()) {
    const k = key(path)
    if (files.has(k)) throw Error('Ambiguous game path')
    files.set(k, { id, size: host.files[id].size, path })
  }
  if (!files.has('default.ttf') && host.font?.byteLength) {
    const bytes = new Uint8Array(host.font)
    files.set('default.ttf', { path:'default.ttf', size:bytes.length, bytes })
  }
  // Manager supplies all existing user files, including the persisted overlay.
  // Never fall back to the read-only tree after a user file was deleted.
  for (const [path, bytes] of host.saves) {
    const k = user(path)
    if (saves.has(k)) throw Error('Ambiguous save path')
    saves.set(k, { path, bytes, size: bytes.length })
  }
  function entry(path) {
    const k = key(path)
    return k.startsWith('save/') ? saves.get(k) : files.get(k)
  }
  function read(path, offset, size) {
    const file = entry(path)
    if (!file || !Number.isSafeInteger(offset) || !Number.isSafeInteger(size) ||
        offset < 0 || size < 0 || size > file.size - offset)
      throw Error('Invalid RFVP file range')
    if (file.bytes) return file.bytes.slice(offset, offset + size)
    const result = new Uint8Array(size)
    if (host.readAt(file.id, offset, result) !== size) throw Error('Short RFVP read')
    return result
  }
  function list(path) {
    const prefix = path === '.' || !path ? '' : key(path) + '/'
    const items = new Map()
    for (const [k, f] of [...files, ...saves]) {
      if (k.startsWith('save/') && !saves.has(k)) continue
      if (!k.startsWith(prefix)) continue
      const name = f.path.replaceAll('\\','/').slice(prefix.length).split('/')[0]
      items.set(name.toLowerCase(), name)
    }
    return [...items.values()]
  }
  return {
    rfvpList: list,
    rfvpFileExists: path => !!entry(path),
    rfvpFileSize: path => entry(path)?.size ?? -1,
    rfvpReadFile: path => read(path, 0, entry(path)?.size),
    rfvpReadRange: read,
    rfvpSave(path, data) {
      const k = user(path)
      if (data.length > 64 * 1024 * 1024) throw Error('Save exceeds Manager limit')
      const name = saves.get(k)?.path ?? files.get(k)?.path ?? k
      const bytes = data.slice()
      host.write(name, bytes)
      saves.set(k, { path: name, bytes, size: bytes.length })
    },
    rfvpDelete(path) {
      const k = user(path)
      if (!saves.has(k)) throw Error('Missing save')
      host.remove(saves.get(k).path)
      saves.delete(k)
    },
  }
}

export function open(module, query, host) {
  if (host.sampleRate !== 48000) throw Error('RFVP requires a clocked 48 kHz PCM host')
  const context = host.canvas.getContext('2d')
  if (!context) throw Error('Offscreen canvas unavailable')
  let source
  Object.assign(globalThis, mount(host), {
    shinkiReadSurface: host.readSurface,
    rfvpPresent(bytes, width, height) {
      if (!source || source.width !== width || source.height !== height)
        source = new OffscreenCanvas(width, height)
      const image = new ImageData(new Uint8ClampedArray(bytes), width, height)
      source.getContext('2d').putImageData(image, 0, 0)
      context.drawImage(source, 0, 0, host.canvas.width, host.canvas.height)
    },
  })
  const listing = host.paths.map((path, i) => [key(path), host.files[i].size])
  return new module.CoreKitSession(query, listing, host.width, host.height)
}
