/**
 * Goftar for the browser: the models run in a worker, on the graphics card when there is WebGPU. Nothing is sent to a server.
 *
 * ```ts
 * import { Goftar } from 'goftar'
 * const goftar = new Goftar({ onProgress: (done, total) => (bar.value = done / total) })
 * const speech = await goftar.say('سلام! حالت چطوره؟', { mood: 'happy' })
 * audio.src = URL.createObjectURL(speech.blob())
 * ```
 */
import type { Call, Methods, Name, Reply, Spoken, Stop } from './calls.js'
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
  type OnProgress,
  type Samples,
  type Transcript,
  type Voice,
  type Wishes,
} from './types.js'

export * from './types.js'

/** Any sound file that the browser can play, the bytes of a WAV file, or samples. */
export type Audio = Blob | Uint8Array | AudioBuffer | Samples

export class Speech extends PlainSpeech {
  /** A WAV file, to play or to save. */
  blob(): Blob {
    return new Blob([this.wav()], { type: 'audio/wav' })
  }
}

export interface Options {
  /** A folder of your site with the model files, laid out as `~/.goftar/models` is. By default they come from where they are published. */
  models?: string
  /** Hears about downloads that a call starts by itself. */
  onProgress?: OnProgress
}

function mono(buffer: AudioBuffer): Samples {
  const samples = new Float32Array(buffer.length)
  for (let channel = 0; channel < buffer.numberOfChannels; channel++) {
    buffer.getChannelData(channel).forEach((x, i) => (samples[i]! += x / buffer.numberOfChannels))
  }
  return { samples, rate: buffer.sampleRate }
}

/** Opens the models when they are first needed, and downloads them (about 560 MB) when the browser has not kept them. */
export class Goftar {
  readonly #worker = new Worker(new URL('./worker.js', import.meta.url), { type: 'module', name: 'goftar' })
  readonly #calls = new Map<number, { resolve(value: unknown): void; reject(error: Error): void; onProgress?: OnProgress | undefined; onPart?: ((part: Spoken) => void) | undefined }>()
  readonly #onProgress?: OnProgress | undefined
  readonly #opened: Promise<void>
  #next = 1
  #closed?: GoftarError

  constructor({ models, onProgress }: Options = {}) {
    this.#onProgress = onProgress
    this.#worker.onmessage = ({ data }: MessageEvent<Reply>) => {
      const call = this.#calls.get(data.id)
      if (!call) return
      if ('progress' in data) return call.onProgress?.(...data.progress)
      if ('part' in data) return call.onPart?.(data.part)
      this.#calls.delete(data.id)
      if ('error' in data) call.reject(new GoftarError(data.error))
      else call.resolve(data.result)
    }
    this.#worker.onerror = ({ message }) => this.#stop(`The worker stopped: ${message || 'it could not be loaded'}`)
    this.#opened = this.#send('open', undefined, models && new URL(models, location.href).href)
    this.#opened.catch(() => undefined) // told by the first call
  }

  #send<N extends Name>(name: N, onProgress: OnProgress | undefined, ...args: Parameters<Methods[N]>): ReturnType<Methods[N]> {
    return new Promise((resolve, reject) => {
      if (this.#closed) return reject(this.#closed)
      const id = this.#next++
      this.#calls.set(id, { resolve, reject, onProgress })
      this.#worker.postMessage({ id, name, args } satisfies Call)
    }) as ReturnType<Methods[N]>
  }
  async #call<N extends Name>(name: N, ...args: Parameters<Methods[N]>): Promise<Awaited<ReturnType<Methods[N]>>> {
    await this.#opened
    return await this.#send(name, this.#onProgress, ...args)
  }
  #stop(why: string) {
    this.#closed = new GoftarError(why)
    this.#worker.terminate()
    for (const { reject } of this.#calls.values()) reject(this.#closed)
    this.#calls.clear()
  }
  async #samples(audio: Audio): Promise<Samples> {
    if (audio instanceof AudioBuffer) return mono(audio)
    if (audio instanceof Uint8Array) return this.#call('readWav', audio)
    if (audio instanceof Blob) return mono(await new OfflineAudioContext(1, 1, RATE).decodeAudioData(await audio.arrayBuffer()))
    return { samples: audio.samples, rate: audio.rate } // a sound of Goftar has more than a worker needs
  }

  /** Stops everything and frees the models. */
  close(): void {
    if (!this.#closed) this.#stop('Goftar is closed')
  }

  /** Gets the model files now, to be kept by the browser. Aborting closes this Goftar's hold on them: make a new one afterwards. */
  async download({ languages = ['fa', 'en'], onProgress = this.#onProgress, signal }: DownloadOptions = {}): Promise<void> {
    signal?.throwIfAborted()
    const abort = () => this.close()
    signal?.addEventListener('abort', abort)
    try {
      await this.#opened
      await this.#send('download', onProgress, languages)
    } catch (error) {
      signal?.throwIfAborted()
      throw error
    } finally {
      signal?.removeEventListener('abort', abort)
    }
  }

  /** Says a text. */
  async say(text: string, wishes: Wishes = {}): Promise<Speech> {
    const { sound, told } = await this.#call('say', requestOf(text, wishes))
    return new Speech(sound, told)
  }

  /**
   * Says a text part by part, so that it can be played while the rest is being made: `for await (const part of goftar.stream(text)) …`.
   * A part is a sentence with the rest behind it, and the times of its words count from its start. With `check: false` the parts are what
   * the model has just made, a fraction of a second each. Mistakes in the text are told before the first part.
   */
  async *stream(text: string, wishes: Wishes = {}): AsyncGenerator<Speech, void, void> {
    await this.#opened
    let id = 0
    const stop = () => this.#closed || this.#worker.postMessage({ stop: id } satisfies Stop)
    yield* parts<Speech>((hear) => {
      const running = this.#send('stream', this.#onProgress, requestOf(text, wishes))
      id = this.#next - 1
      const call = this.#calls.get(id)
      if (call) call.onPart = ({ sound, told }) => void hear(new Speech(sound, told))
      return running
    }, stop)
  }

  /** Makes a recording, or the sound of another model, follow its text: rests, drawn-out words, tags, pitch and level. */
  async follow(text: string, audio: Audio, manner: Manner = {}): Promise<Speech> {
    const { sound, told } = await this.#call('follow', requestOf(text, manner), await this.#samples(audio), manner.language ?? 'fa')
    return new Speech(sound, told)
  }

  /** Writes down what is said, and when each word is said. Long recordings are fine. */
  async transcribe(audio: Audio, { language = 'fa' }: { language?: Language } = {}): Promise<Transcript> {
    return this.#call('transcribe', await this.#samples(audio), language)
  }

  /** Makes a voice of 3 to 5 seconds of clean speech of one person. Ask people before you copy their voice. */
  async addVoice(name: string, clip: Audio, { mood = 'neutral' }: { mood?: Mood } = {}): Promise<void> {
    await this.#call('addVoice', name, mood, await this.#samples(clip))
  }
  async removeVoice(name: string): Promise<void> {
    await this.#call('removeVoice', name)
  }
  async voices(): Promise<Voice[]> {
    return this.#call('voices')
  }
}
