/** Calls from the page to the worker. */
import type { OnProgress, Samples, Told, Voice, Transcript, Language, Mood } from './types.js'

export type Spoken = { sound: Float32Array<ArrayBuffer>; told: Told }

/** What the worker can do. */
export interface Methods {
  open(folder?: string): Promise<void>
  download(languages: Language[]): Promise<void>
  say(request: string): Promise<Spoken>
  stream(request: string): Promise<void>
  follow(request: string, recording: Samples, language: Language): Promise<Spoken>
  transcribe(recording: Samples, language: Language): Promise<Transcript>
  addVoice(name: string, mood: Mood, clip: Samples): Promise<void>
  removeVoice(name: string): Promise<void>
  voices(): Promise<Voice[]>
  readWav(file: Uint8Array): Promise<Samples>
}
export type Name = keyof Methods
export interface Call {
  id: number
  name: Name
  args: unknown[]
}
/** Ends the stream of an earlier call. */
export interface Stop {
  stop: number
}
export type Reply = { id: number } & ({ result: unknown } | { part: Spoken } | { error: string } | { progress: Parameters<OnProgress> })
