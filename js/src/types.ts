/** What Node.js and the browser have in common. */

/** Samples a second of every sound that Goftar gives back. */
export const RATE = 24_000

export type Language = 'fa' | 'en'
export type Mood = 'neutral' | 'happy' | 'excited' | 'angry' | 'afraid' | 'sad' | 'soft'

/** What can be asked of a text that is given to a recording. docs/reference.md tells what each wish does. */
export interface Manner {
  /** 'fa' by default. */
  language?: Language
  mood?: Mood
  /** A narrator rests longer than a character. */
  teller?: boolean
  /** How much of a natural rest is made: 0 none, 1 natural (default), 1.4 deliberate. */
  rests?: number
  /** 1 is as the model says it, 0.8 slower. */
  speed?: number
  /** The fastest reading that is accepted; a faster one is slowed down, by a third at most. */
  wordsPerMinute?: number
  /** Semitones, by the same person. */
  pitch?: number
  /** LUFS, -18 by default; null leaves the level alone. */
  loudness?: number | null
  /** Other spellings, or sounds in IPA: `{ 'کدوی': '/kæduje/' }`. */
  pronunciations?: Record<string, string>
  /** Whether tags such as `<break time="500ms"/>` are commands; true by default. */
  markup?: boolean
}
/** Everything that can be asked of speech. */
export interface Wishes extends Manner {
  voice?: string
  /** How many good takes are compared, 2 by default. More is better and slower. */
  takes?: number
  seed?: number
  /** Whether takes are checked by the recogniser, true by default. Without it no rest and no tag can be placed. */
  check?: boolean
}

/** A word and when it is said, in seconds. */
export interface Word {
  text: string
  start: number
  end: number
}
export interface Transcript {
  text: string
  words: Word[]
}
export interface Voice {
  name: string
  /** The moods for which it has a clip of its own. */
  moods: Mood[]
  added: boolean
}
/** What was found out about the take that was chosen. */
export interface Report {
  seed: number
  /** How many takes were made. */
  tried: number
  /** What the recogniser heard, and how much that is like the text: 1 is every letter. */
  heard: string | null
  accuracy: number | null
  /** Whether the take can be used without listening. */
  sound: boolean
  /** Ends of sentences that the voice ran through. */
  missedRests: number
  /** Questions that sound like plain sentences. */
  flatQuestions: number
  hiss: boolean
  speed: number
  traits: { pitch: number | null; pitchDrift: number; toneDrift: number }
  /** What could not be done as it was asked. */
  warnings: string[]
}
/** Mono samples from -1 to 1 with their rate, as an `AudioBuffer` or a microphone gives them. */
export interface Samples {
  samples: Float32Array
  rate: number
}
/** Hears how many bytes of how many are there. */
export type OnProgress = (done: number, total: number) => void

export interface DownloadOptions {
  /** Both by default. */
  languages?: Language[]
  onProgress?: OnProgress
  signal?: AbortSignal
}

export class GoftarError extends Error {
  override readonly name = 'GoftarError'
}

export class Sound implements Samples {
  readonly rate = RATE
  constructor(readonly samples: Float32Array<ArrayBuffer>) {}
  get seconds(): number {
    return this.samples.length / RATE
  }
  /** A WAV file of 16 bits. */
  wav(): Uint8Array<ArrayBuffer> {
    const size = this.samples.length * 2
    const file = new DataView(new ArrayBuffer(44 + size))
    const text = (at: number, letters: string) => [...letters].forEach((letter, i) => file.setUint8(at + i, letter.charCodeAt(0)))
    text(0, 'RIFF')
    file.setUint32(4, 36 + size, true)
    text(8, 'WAVEfmt ')
    file.setUint32(16, 16, true)
    file.setUint16(20, 1, true) // PCM
    file.setUint16(22, 1, true) // channel
    file.setUint32(24, RATE, true)
    file.setUint32(28, RATE * 2, true)
    file.setUint16(32, 2, true)
    file.setUint16(34, 16, true)
    text(36, 'data')
    file.setUint32(40, size, true)
    this.samples.forEach((x, i) => file.setInt16(44 + i * 2, Math.round(Math.max(-1, Math.min(1, x)) * 32767), true))
    return new Uint8Array(file.buffer)
  }
}
export class Speech extends Sound {
  /** Each word of the text and when it is said. */
  readonly words: Word[]
  readonly report: Report
  constructor(samples: Float32Array<ArrayBuffer>, told: Told) {
    super(samples)
    this.words = told.words
    this.report = reportOf(told)
  }
}

/** The answer of the library to `say` and `follow`. */
export interface Told {
  words: Word[]
  report: Record<string, unknown>
}

const renamed = (value: unknown, name: (key: string) => string): unknown =>
  value && typeof value === 'object' && !Array.isArray(value)
    ? Object.fromEntries(Object.entries(value).map(([key, inner]) => [name(key), renamed(inner, name)]))
    : value

const reportOf = (told: Told): Report =>
  renamed(told.report, (key) => key.replace(/_(\w)/g, (_, letter: string) => letter.toUpperCase())) as Report

/** The request of the library, whose names are written with `_`. Wishes that are undefined are left out. */
export function requestOf(text: string, { pronunciations = {}, ...wishes }: Wishes): string {
  const fields = renamed(wishes, (key) => key.replace(/[A-Z]/g, (letter) => `_${letter.toLowerCase()}`)) as object
  return JSON.stringify({ text, ...fields, pronunciations: Object.entries(pronunciations).map(([word, use]) => ({ word, use })) })
}
