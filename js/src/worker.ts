/** Runs the models beside the page. Calls are done one after another. */
import type { Call, Methods, Name, Reply } from './calls.js'
import { Files, type File } from './files.js'
import { HEARS, TinyAsr } from './tinyasr.js'
import { GoftarError, RATE, type Language, type Mood, type OnProgress, type Samples, type Told, type Voice, type Word } from './types.js'
import load, * as wasm from './wasm/goftar_web.js'

let files = new Files()
let speaker: Promise<wasm.Speaker> | undefined
const listeners = new Map<Language, Promise<TinyAsr>>()
/** Voices by name, then by mood. Those of Pokka are neutral and appear here at their first use. */
const voices = new Map<string, Map<Mood, Float32Array>>()
let progress: OnProgress = () => undefined

const list = (kind: Parameters<typeof wasm.files>[0], code = '') => JSON.parse(wasm.files(kind, code)) as File[]
/** Picks by ending, so that the order in the library does not matter. */
const byName = (names: File[], contents: Uint8Array<ArrayBuffer>[], ...endings: string[]) =>
  endings.map((ending) => {
    const found = contents[names.findIndex(({ name }) => name.endsWith(ending))]
    if (!found) throw new GoftarError(`${ending} is missing`)
    return found
  })

function speaking(): Promise<wasm.Speaker> {
  speaker ??= (async () => {
    const wanted = list('speaking')
    const [config, tokenizer, weights] = byName(wanted, await files.readAll(wanted, progress), 'config.json', 'tokenizer-v5.json', '.safetensors')
    const text = (bytes?: Uint8Array) => new TextDecoder().decode(bytes)
    const made = new wasm.Speaker(text(config), weights!, text(tokenizer))
    if ('gpu' in navigator) await made.use_gpu().catch((error: unknown) => console.warn('Goftar works without the graphics card:', error))
    return made
  })()
  speaker.catch(() => (speaker = undefined)) // a failed download may be tried again
  return speaker
}

function listening(language: Language): Promise<TinyAsr> {
  const known = listeners.get(language)
  if (known) return known
  const loading = (async () => {
    const wanted = list('listening', language)
    return TinyAsr.load(byName(wanted, await files.readAll(wanted, progress), '.wasm', '.onnx.gz', '.tzf.gz'), language)
  })()
  listeners.set(language, loading)
  loading.catch(() => listeners.delete(language))
  return loading
}

async function wordsOf({ samples, rate }: Samples, language: Language): Promise<Word[]> {
  const listener = await listening(language)
  try {
    return listener.words(wasm.resample(samples, rate, HEARS))
  } catch (error) {
    // After a trap the memory of the recogniser cannot be trusted, so the next call loads it again.
    listeners.delete(language)
    throw error
  }
}

async function voiceOf(name: string, mood: Mood): Promise<Float32Array> {
  const known = voices.get(name)
  const voice = known?.get(mood) ?? known?.get('neutral')
  if (voice) return voice
  const [file] = await files.readAll(list('voice', name))
  const read = wasm.read_voice(file!)
  keep(name, 'neutral', read)
  return read
}
function keep(name: string, mood: Mood, voice: Float32Array) {
  const moods = voices.get(name) ?? new Map<Mood, Float32Array>()
  voices.set(name, moods.set(mood, voice))
}

function result(spoken: wasm.Spoken) {
  const answer = { sound: spoken.sound(), told: JSON.parse(spoken.json()) as Told }
  spoken.free()
  return answer
}

const methods: Methods = {
  async open(folder) {
    files = new Files(folder)
    await load()
  },
  async download(languages) {
    const all = [...list('speaking'), ...languages.flatMap((code) => [...list('listening', code), ...list('voice', wasm.default_voice(code))])]
    await files.readAll([...new Map(all.map((file) => [file.name, file])).values()], progress)
  },
  async say(request) {
    const task = new wasm.Task(request)
    const language = task.language() as Language
    const voice = await voiceOf(task.voice(), task.mood() as Mood)
    const pokka = await speaking()
    for (let seed = task.next_seed(); seed !== undefined; seed = task.next_seed()) {
      const samples = await pokka.speak(task.for_model(), voice, language, seed)
      const heard = task.check() && samples.length ? JSON.stringify(await wordsOf({ samples, rate: RATE }, language)) : undefined
      task.add(seed, samples, heard)
    }
    return result(task.finish())
  },
  async follow(request, recording, language) {
    const heard = await wordsOf(recording, language)
    return result(wasm.follow_text(request, wasm.resample(recording.samples, recording.rate, RATE), JSON.stringify(heard)))
  },
  async transcribe(recording, language) {
    const words = await wordsOf(recording, language)
    return { text: words.map(({ text }) => text).join(' '), words }
  },
  async addVoice(name, mood, clip) {
    if (!name.trim()) throw new GoftarError('A voice needs a name')
    keep(name, mood, (await speaking()).voice_of(clip.samples, clip.rate))
  },
  async removeVoice(name) {
    voices.delete(name)
  },
  async voices() {
    const presets = new Set(wasm.preset_names())
    const names = [...new Set([...voices.keys(), ...presets])].sort()
    return names.map((name): Voice => ({ name, moods: [...(voices.get(name)?.keys() ?? [])], added: !presets.has(name) }))
  },
  async readWav(file) {
    return { samples: wasm.read_wav(file), rate: RATE }
  },
}

let queue: Promise<unknown> = Promise.resolve()
self.onmessage = ({ data: { id, name, args } }: MessageEvent<Call>) => {
  const reply = (answer: { result: unknown } | { error: string } | { progress: Parameters<OnProgress> }) => self.postMessage({ id, ...answer } satisfies Reply)
  queue = queue.then(async () => {
    progress = (...bytes) => reply({ progress: bytes })
    try {
      const method = methods[name as Name] as (...args: unknown[]) => Promise<unknown>
      reply({ result: await method(...args) })
    } catch (error) {
      reply({ error: error instanceof Error ? error.message : String(error) })
    }
  })
}
