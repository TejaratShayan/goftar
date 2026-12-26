/** TinyASR in a browser. The same as crates/goftar/src/tinyasr.rs, with the WebAssembly of the browser. */
import { gunzip } from './files.js'
import { GoftarError, type Language, type Word } from './types.js'

/** The C interface of TinyASR as its WebAssembly build exports it; pointers are numbers. */
interface Exports {
  memory: WebAssembly.Memory
  tinyasr_alloc(size: number): number
  tinyasr_dealloc(pointer: number, size: number): void
  tinyasr_load(model: number, modelSize: number, activity: number, activitySize: number, error: number, errorSize: number): number
  tinyasr_file_new(models: number, language: number, beam: number, error: number, errorSize: number): number
  tinyasr_file_push(file: number, sound: number, count: number): void
  tinyasr_file_finish(file: number): void
  tinyasr_file_next(file: number): number
  tinyasr_file_free(file: number): void
}

const ERROR_SIZE = 512
const LEAD = 0.3 // seconds of silence that help it to catch the first word
const TAIL = 0.5
export const HEARS = 16_000

export class TinyAsr {
  #models = 0
  private constructor(
    private readonly api: Exports,
    private readonly language: Language,
  ) {}

  /** `files` are the program, the voice activity model and the model of the language. */
  static async load([program, activity, model]: Uint8Array<ArrayBuffer>[], language: Language): Promise<TinyAsr> {
    if (!program || !activity || !model) throw new GoftarError('TinyASR needs three files')
    const [{ instance }, vad, words] = await Promise.all([
      WebAssembly.instantiate(program, { env: { now: () => performance.now() / 1000 } }),
      gunzip(activity),
      gunzip(model),
    ])
    const asr = new TinyAsr(instance.exports as unknown as Exports, language)
    asr.#models = asr.lend(words, (m) =>
      asr.lend(vad, (v) => asr.checked((error) => asr.api.tinyasr_load(m, words.length, v, vad.length, error, ERROR_SIZE))),
    )
    return asr
  }

  private get memory() {
    return new Uint8Array(this.api.memory.buffer)
  }
  private textAt(pointer: number): string {
    return new TextDecoder().decode(this.memory.slice(pointer, this.memory.indexOf(0, pointer)))
  }
  /** Copies bytes into the module for the time of one call. */
  private lend<T>(bytes: Uint8Array, use: (pointer: number) => T): T {
    const pointer = this.api.tinyasr_alloc(bytes.length)
    this.memory.set(bytes, pointer)
    try {
      return use(pointer)
    } finally {
      this.api.tinyasr_dealloc(pointer, bytes.length)
    }
  }
  /** Runs a constructor that returns 0 and a message when it fails. */
  private checked(make: (error: number) => number): number {
    return this.lend(new Uint8Array(ERROR_SIZE), (error) => {
      const made = make(error)
      if (!made) throw new GoftarError(`TinyASR: ${this.textAt(error)}`)
      return made
    })
  }

  /** The words of a sound of 16 kHz, and when each is said. */
  words(sound: Float32Array): Word[] {
    const { api } = this
    const lead = LEAD * HEARS
    const samples = new Float32Array(lead + sound.length + TAIL * HEARS)
    samples.set(sound, lead)
    const code = new TextEncoder().encode(`${this.language}\0`)
    const file = this.lend(code, (language) => this.checked((error) => api.tinyasr_file_new(this.#models, language, 0, error, ERROR_SIZE)))
    try {
      this.lend(new Uint8Array(samples.buffer), (pointer) => api.tinyasr_file_push(file, pointer, samples.length))
      api.tinyasr_file_finish(file)
      const words: Word[] = []
      for (let piece = api.tinyasr_file_next(file); piece; piece = api.tinyasr_file_next(file)) {
        words.push(...(JSON.parse(this.textAt(piece)) as Word[]))
      }
      const time = (at: number) => Math.min(Math.max(at - LEAD, 0), sound.length / HEARS)
      return words.map(({ text, start, end }) => ({ text: text.trim(), start: time(start), end: time(end) }))
    } finally {
      api.tinyasr_file_free(file)
    }
  }
}
