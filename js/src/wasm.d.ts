/** What crates/goftar-web/build.sh puts into dist/wasm; written by hand, so that this package can be checked without building it. */
declare module '*/goftar_web.js' {
  type Floats = Float32Array<ArrayBuffer>
  export default function load(): Promise<unknown>
  export function files(kind: 'speaking' | 'listening' | 'voice', code: string): string
  export function preset_names(): string[]
  export function default_voice(language: string): string
  export function read_voice(file: Uint8Array): Floats
  export function read_wav(file: Uint8Array): Floats
  export function resample(sound: Float32Array, from: number, to: number): Floats
  export function follow_text(request: string, sound: Float32Array, heard: string): Spoken
  export class Spoken {
    sound(): Floats
    json(): string
    free(): void
  }
  export class Speaker {
    constructor(config: string, weights: Uint8Array, tokenizer: string)
    use_gpu(): Promise<void>
    voice_of(recording: Float32Array, rate: number): Floats
    speak(text: string, voice: Float32Array, language: string, seed: number): Promise<Floats>
    /** `each` returns false to stop. */
    speak_live(text: string, voice: Float32Array, language: string, seed: number, each: (part: Floats) => boolean): Promise<void>
  }
  export class Task {
    constructor(request: string)
    static parts(request: string): Task[]
    rest(): Floats
    live_json(): string
    language(): string
    voice(): string
    mood(): string
    check(): boolean
    for_model(): string
    next_seed(): number | undefined
    add(seed: number, sound: Float32Array, heard?: string): void
    /** Frees the task. */
    finish(): Spoken
    free(): void
  }
}
