/**
 * Goftar for Node.js, through the shared library.
 *
 * ```ts
 * import { Goftar } from 'goftar'
 * const goftar = new Goftar()
 * const speech = await goftar.say('سلام! حالت چطوره؟', { mood: 'happy' })
 * await speech.save('hello.wav')
 * ```
 */
import { existsSync } from 'node:fs'
import { readFile, writeFile } from 'node:fs/promises'
import { fileURLToPath } from 'node:url'
import koffi from 'koffi'
import { parts } from './parts.js'
import {
  GoftarError,
  RATE,
  requestOf,
  Speech as PlainSpeech,
  type DownloadOptions,
  type Language,
  type Manner,
  type Mood,
  type Samples,
  type Told,
  type Transcript,
  type Voice,
  type Wishes,
} from './types.js'

export * from './types.js'

/** The path or the bytes of a WAV file, or samples. */
export type Audio = string | URL | Uint8Array | Samples

type Pointer = unknown
/** A function of the library. `async` runs it in a thread of its own, so the program goes on meanwhile. */
interface Native<A extends unknown[], R = Pointer> {
  (...args: A): R
  async(...args: [...A, (error: Error | null, result: R) => void]): void
}
type Hearing = Native<[Pointer, string, Float32Array, number, number]>

const FILES: Partial<Record<NodeJS.Platform, string>> = { win32: 'goftar.dll', darwin: 'libgoftar.dylib' }

function libraryPath(): string {
  if (process.env['GOFTAR_LIBRARY']) return process.env['GOFTAR_LIBRARY']
  const file = FILES[process.platform] ?? 'libgoftar.so'
  // In the package, or in the build folder of Cargo in the repository.
  const places = [`../native/${process.platform}-${process.arch}/${file}`, `../../target/release/${file}`]
  const found = places.map((place) => fileURLToPath(new URL(place, import.meta.url))).find(existsSync)
  if (found) return found
  throw new GoftarError(`There is no ${file} for ${process.platform}-${process.arch}. Build it with \`cargo build --release\`, or give its path in GOFTAR_LIBRARY`)
}

function open() {
  const library = koffi.load(libraryPath())
  const progress = koffi.proto('int GoftarProgress(uint64_t done, uint64_t total, void *context)')
  const hear = koffi.proto('int GoftarHear(void *part, void *context)')
  const f = <T>(declaration: string) => library.func(declaration) as unknown as T
  return {
    progress: koffi.pointer(progress),
    hear: koffi.pointer(hear),
    version: f<() => string>('const char *goftar_version()'),
    open: f<(options: string, error: [Pointer]) => Pointer>('void *goftar_open(const char *options, _Out_ void **error)'),
    close: f<(goftar: Pointer) => void>('void goftar_close(void *goftar)'),
    download: f<Native<[Pointer, string, unknown, null]>>('void *goftar_download(void *goftar, const char *request, GoftarProgress *progress, void *context)'),
    say: f<Native<[Pointer, string]>>('void *goftar_say(void *goftar, const char *request)'),
    stream: f<Native<[Pointer, string, unknown, null]>>('void *goftar_stream(void *goftar, const char *request, GoftarHear *hear, void *context)'),
    follow: f<Hearing>('void *goftar_follow(void *goftar, const char *request, const float *sound, size_t count, uint32_t rate)'),
    transcribe: f<Hearing>('void *goftar_transcribe(void *goftar, const char *request, const float *sound, size_t count, uint32_t rate)'),
    addVoice: f<Hearing>('void *goftar_add_voice(void *goftar, const char *request, const float *clip, size_t count, uint32_t rate)'),
    removeVoice: f<(goftar: Pointer, request: string) => Pointer>('void *goftar_remove_voice(void *goftar, const char *request)'),
    voices: f<(goftar: Pointer) => Pointer>('void *goftar_voices(void *goftar)'),
    readWav: f<(file: Uint8Array, size: number) => Pointer>('void *goftar_read_wav(const uint8_t *bytes, size_t count)'),
    resultError: f<(result: Pointer) => string | null>('const char *goftar_result_error(void *result)'),
    resultJson: f<(result: Pointer) => string>('const char *goftar_result_json(void *result)'),
    resultSound: f<(result: Pointer) => Pointer>('void *goftar_result_sound(void *result)'),
    resultCount: f<(result: Pointer) => number>('size_t goftar_result_count(void *result)'),
    resultFree: f<(result: Pointer) => void>('void goftar_result_free(void *result)'),
  }
}
let opened: ReturnType<typeof open> | undefined
const library = () => (opened ??= open())

export const version = (): string => library().version()

/** Copies what a call gave back, and frees it. */
function take(result: Pointer) {
  const { resultError, resultJson, resultSound, resultCount, resultFree } = library()
  try {
    const error = resultError(result)
    if (error) throw new GoftarError(error)
    const size = resultCount(result) * Float32Array.BYTES_PER_ELEMENT
    const sound = size ? koffi.view(resultSound(result), size).slice(0) : new ArrayBuffer(0)
    return { told: JSON.parse(resultJson(result)) as unknown, sound: new Float32Array(sound as ArrayBuffer) }
  } finally {
    resultFree(result)
  }
}

async function samplesOf(audio: Audio): Promise<Samples> {
  if (typeof audio === 'string' || audio instanceof URL) audio = await readFile(audio)
  if (!(audio instanceof Uint8Array)) return audio
  return { samples: take(library().readWav(audio, audio.length)).sound, rate: RATE }
}

export class Speech extends PlainSpeech {
  /** Writes a WAV file. */
  save(path: string | URL): Promise<void> {
    return writeFile(path, this.wav())
  }
}

export interface Options {
  /** The folder of the models; `~/.goftar/models` by default. */
  models?: string
  /** Never use the internet: a file that is missing is an error. */
  offline?: boolean
}

/**
 * Opens the models when they are first needed, and downloads them (about 560 MB) when they are not there. Calls may overlap; one sentence
 * is made at a time, on all processors, beside the event loop.
 */
export class Goftar {
  readonly #handle: Pointer
  #running = 0
  #closed = false

  constructor(options: Options = {}) {
    const failed: [Pointer] = [null]
    this.#handle = library().open(JSON.stringify(options), failed)
    if (!this.#handle) take(failed[0])
  }

  async #call<A extends unknown[]>(native: Native<A>, ...args: A) {
    if (this.#closed) throw new GoftarError('Goftar is closed')
    this.#running++
    try {
      return take(await new Promise<Pointer>((resolve, reject) => native.async(...args, (error, result) => (error ? reject(error) : resolve(result)))))
    } finally {
      this.#running--
      this.#free()
    }
  }
  #free() {
    if (this.#closed && !this.#running) library().close(this.#handle)
  }
  async #hear(native: Hearing, request: string, audio: Audio) {
    const { samples, rate } = await samplesOf(audio)
    return this.#call(native, this.#handle, request, samples, samples.length, rate)
  }

  /** Frees the models, as soon as nothing is running. */
  close(): void {
    if (this.#closed) return
    this.#closed = true
    this.#free()
  }
  [Symbol.dispose](): void {
    this.close()
  }

  /** Gets the model files now. */
  async download({ languages = ['fa', 'en'], onProgress, signal }: DownloadOptions = {}): Promise<void> {
    signal?.throwIfAborted()
    const report = (done: number | bigint, total: number | bigint) => {
      onProgress?.(Number(done), Number(total))
      return signal?.aborted ? 0 : 1
    }
    const callback = koffi.register(report, library().progress)
    try {
      await this.#call(library().download, this.#handle, JSON.stringify({ languages }), callback, null)
    } catch (error) {
      signal?.throwIfAborted()
      throw error
    } finally {
      koffi.unregister(callback)
    }
  }

  /** Says a text. */
  async say(text: string, wishes: Wishes = {}): Promise<Speech> {
    const { told, sound } = await this.#call(library().say, this.#handle, requestOf(text, wishes))
    return new Speech(sound, told as Told)
  }

  /**
   * Says a text part by part, so that it can be played while the rest is being made: `for await (const part of goftar.stream(text)) …`.
   * A part is a sentence with the rest behind it, and the times of its words count from its start. With `check: false` the parts are what
   * the model has just made, a fraction of a second each. Mistakes in the text are told before the first part.
   */
  async *stream(text: string, wishes: Wishes = {}): AsyncGenerator<Speech, void, void> {
    yield* parts<Speech>(async (hear) => {
      const receive = (part: Pointer) => {
        const { told, sound } = take(part)
        return Number(hear(new Speech(sound, told as Told)))
      }
      const callback = koffi.register(receive, library().hear)
      try {
        await this.#call(library().stream, this.#handle, requestOf(text, wishes), callback, null)
      } finally {
        koffi.unregister(callback)
      }
    })
  }

  /** Makes a recording, or the sound of another model, follow its text: rests, drawn-out words, tags, pitch and level. */
  async follow(text: string, audio: Audio, manner: Manner = {}): Promise<Speech> {
    const { told, sound } = await this.#hear(library().follow, requestOf(text, manner), audio)
    return new Speech(sound, told as Told)
  }

  /** Writes down what is said, and when each word is said. Long recordings are fine. */
  async transcribe(audio: Audio, { language = 'fa' }: { language?: Language } = {}): Promise<Transcript> {
    return (await this.#hear(library().transcribe, JSON.stringify({ language }), audio)).told as Transcript
  }

  /** Makes a voice of 3 to 5 seconds of clean speech of one person. Ask people before you copy their voice. */
  async addVoice(name: string, clip: Audio, { mood = 'neutral' }: { mood?: Mood } = {}): Promise<void> {
    await this.#hear(library().addVoice, JSON.stringify({ name, mood }), clip)
  }
  removeVoice(name: string): void {
    this.#open()
    take(library().removeVoice(this.#handle, JSON.stringify({ name })))
  }
  voices(): Voice[] {
    this.#open()
    return take(library().voices(this.#handle)).told as Voice[]
  }
  #open() {
    if (this.#closed) throw new GoftarError('Goftar is closed')
  }
}
