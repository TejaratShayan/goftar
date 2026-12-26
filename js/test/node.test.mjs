import assert from 'node:assert/strict'
import { mkdtempSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { test } from 'node:test'
import { Goftar, GoftarError, version } from 'goftar'
import { requestOf } from '../dist/types.js'

const empty = () => mkdtempSync(join(tmpdir(), 'goftar-'))
const models = process.env.GOFTAR_MODELS

test('names are written as the library wants them', () => {
  const sent = JSON.parse(requestOf('سلام', { wordsPerMinute: 120, loudness: null, takes: undefined, pronunciations: { کدوی: '/kæduje/' } }))
  assert.deepEqual(sent, { text: 'سلام', words_per_minute: 120, loudness: null, pronunciations: [{ word: 'کدوی', use: '/kæduje/' }] })
})

test('mistakes are told before anything is loaded', async () => {
  using goftar = new Goftar({ models: empty(), offline: true })
  assert.match(version(), /^\d+\.\d+\.\d+$/)
  await assert.rejects(goftar.say('<foo>سلام'), new GoftarError('<foo> is not supported'))
  await assert.rejects(goftar.say('سلام', { takess: 3 }), /unknown field `takess`/)
  await assert.rejects(goftar.say('سلام'), /is missing in/)
  assert.throws(() => new Goftar({ modells: '' }), /unknown field/)
})

test('a stream tells mistakes before its first part', async () => {
  using goftar = new Goftar({ models: empty(), offline: true })
  const text = 'یه روز سرد بود. برف هم می‌اومد.'
  await assert.rejects(goftar.stream(text, { check: false, pitch: 2 }).next(), /pitch needs whole/)
  await assert.rejects(goftar.stream(text).next(), /is missing in/)
})

test('a closed one is not used', async () => {
  const goftar = new Goftar()
  goftar.close()
  goftar.close()
  assert.throws(() => goftar.voices(), /closed/)
  await assert.rejects(goftar.say('سلام'), /closed/)
})

test('says, hears, copies a voice and follows a text', { skip: !models && 'GOFTAR_MODELS is not set' }, async () => {
  using goftar = new Goftar()
  let ticks = 0
  const clock = setInterval(() => ticks++, 20)
  const speech = await goftar.say('سلام! حالت چطوره؟', { takes: 1 })
  clearInterval(clock)
  assert.ok(ticks > 5, 'the event loop goes on')
  assert.ok(speech.report.sound)
  assert.equal(speech.report.missedRests, 0)
  assert.equal(speech.words.length, 3)
  const text = 'یه روز سرد بود. برف هم می‌اومد. همه خونه بودن.'
  const sentences = await Array.fromAsync(goftar.stream(text, { takes: 1 }))
  assert.deepEqual(sentences.map(({ words }) => words.length), [4, 3, 3])
  let live = 0
  for await (const part of goftar.stream(text, { check: false })) {
    assert.ok(part.samples.length)
    if (++live === 4) break
  }
  assert.equal(live, 4)
  const file = join(empty(), 'hello.wav')
  await speech.save(file)
  assert.match((await goftar.transcribe(file)).text, /حالت چطوره/)
  await goftar.addVoice('copy', speech)
  assert.ok(goftar.voices().some(({ name, added }) => name === 'copy' && added))
  const [copied, slow] = await Promise.all([goftar.say('فردا می‌بینمت.', { voice: 'copy', takes: 1 }), goftar.follow('سلام! حالت چطوره؟', speech.wav(), { speed: 0.8 })])
  assert.match(copied.report.heard, /فردا/)
  assert.ok(slow.seconds > speech.seconds)
  goftar.removeVoice('copy')
  await assert.rejects(goftar.say('سلام', { voice: 'copy' }), /There is no voice/)
  let last = []
  await goftar.download({ languages: ['fa'], onProgress: (...bytes) => (last = bytes) })
  assert.ok(last[0] > 5e8 && last[0] === last[1])
})
