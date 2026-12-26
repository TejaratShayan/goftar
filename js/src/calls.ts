/** Calls from the page to the worker. */
import type { OnProgress, Samples, Told, Voice, Transcript, Language, Mood } from './types.js'

type Spoken = { sound: Float32Array<ArrayBuffer>; told: Told }

/** What the worker can do. */
export interface Methods {
  open(folder?: string): Promise<void>
  download(languages: Language[]): Promise<void>
  say(request: string): Promise<Spoken>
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
export type Reply = { id: number } & ({ result: unknown } | { error: string } | { progress: Parameters<OnProgress> })
