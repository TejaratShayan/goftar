/** The model files in a browser: fetched once, checked, and kept in the cache of the site. */
import { GoftarError, type OnProgress } from './types.js'

export interface File {
  name: string
  url: string
  size: number
  sha256: string
}

const CACHE = 'goftar-models'

export class Files {
  /** `folder` is where a site keeps the files itself, under the names that the library gives them. */
  constructor(private readonly folder?: string) {}

  private address = ({ name, url }: File) => (this.folder ? `${this.folder.replace(/\/$/, '')}/${name}` : url)

  async read(file: File, onBytes?: (got: number) => void): Promise<Uint8Array<ArrayBuffer>> {
    const address = this.address(file)
    // Without https there is no cache; then the files are fetched each time.
    const cache = await globalThis.caches?.open(CACHE)
    const kept = await cache?.match(address)
    if (kept) {
      const bytes = new Uint8Array(await kept.arrayBuffer())
      if (bytes.length === file.size) {
        onBytes?.(file.size)
        return bytes
      }
    }
    const response = await fetch(address)
    if (!response.ok || !response.body) throw new GoftarError(`${address}: HTTP ${response.status}`)
    const bytes = new Uint8Array(file.size)
    let got = 0
    for (const reader = response.body.getReader(); ; ) {
      const { done, value } = await reader.read()
      if (done) break
      if (got + value.length > file.size) throw new GoftarError(`${address} is not the expected file`)
      bytes.set(value, got)
      got += value.length
      onBytes?.(got)
    }
    const digest = await globalThis.crypto.subtle?.digest('SHA-256', bytes)
    const sum = digest && [...new Uint8Array(digest)].map((byte) => byte.toString(16).padStart(2, '0')).join('')
    if (got !== file.size || (sum && sum !== file.sha256)) throw new GoftarError(`${address} is not the expected file`)
    // A full disk only means that it is fetched again next time.
    await cache?.put(address, new Response(bytes)).catch(() => undefined)
    return bytes
  }

  /** Reads several files and tells how far all of them are. */
  async readAll(files: File[], onProgress?: OnProgress): Promise<Uint8Array<ArrayBuffer>[]> {
    const total = files.reduce((sum, { size }) => sum + size, 0)
    const got = files.map(() => 0)
    return Promise.all(
      files.map((file, i) =>
        this.read(file, (bytes) => {
          got[i] = bytes
          onProgress?.(got.reduce((a, b) => a + b, 0), total)
        }),
      ),
    )
  }
}

export async function gunzip(bytes: Uint8Array<ArrayBuffer>): Promise<Uint8Array<ArrayBuffer>> {
  return new Uint8Array(await new Response(new Blob([bytes]).stream().pipeThrough(new DecompressionStream('gzip'))).arrayBuffer())
}
