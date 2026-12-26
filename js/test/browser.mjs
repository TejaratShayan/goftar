// Runs the package in a real browser without a window: GOFTAR_MODELS=… CHROME=path/to/chrome node test/browser.mjs
import assert from 'node:assert/strict'
import { spawn } from 'node:child_process'
import { createReadStream, existsSync, mkdtempSync, rmSync, statSync } from 'node:fs'
import { createServer } from 'node:http'
import { tmpdir } from 'node:os'
import { extname, join, normalize } from 'node:path'
import { setTimeout as wait } from 'node:timers/promises'

const { GOFTAR_MODELS: models, CHROME: chrome = 'google-chrome' } = process.env
if (!models) throw new Error('GOFTAR_MODELS is not set')
const SECONDS = 90
const TYPES = { '.js': 'text/javascript', '.wasm': 'application/wasm', '.html': 'text/html' }
const roots = { dist: new URL('../dist', import.meta.url).pathname.replace(/^\/(\w:)/, '$1'), models }

const server = createServer(({ url }, response) => {
  if (url === '/') return response.setHeader('content-type', 'text/html').end('<!doctype html><title>Goftar</title>')
  const [, root, rest] = /^\/(\w+)\/(.*)$/.exec(url) ?? []
  const file = roots[root] && join(roots[root], normalize(`/${rest}`))
  if (!file || !existsSync(file)) return response.writeHead(404).end()
  response.writeHead(200, { 'content-type': TYPES[extname(file)] ?? 'application/octet-stream', 'content-length': statSync(file).size })
  createReadStream(file).pipe(response)
}).listen(0, '127.0.0.1')
await new Promise((resolve) => server.once('listening', resolve))
const address = `http://127.0.0.1:${server.address().port}/`

/** Runs in the page. */
async function scenario() {
  const { Goftar } = await import(`${location.origin}/dist/browser.js`)
  const seen = []
  const goftar = new Goftar({ models: '/models', onProgress: (...bytes) => (seen[0] = bytes) })
  const failed = (promise) => promise.then(() => 'nothing', ({ name, message }) => `${name}: ${message}`)
  const step = (name) => console.log(name, Math.round(performance.now()))
  const wrong = await failed(goftar.say('<foo>سلام'))
  const began = performance.now()
  step('wrong')
  const speech = await goftar.say('سلام! حالت چطوره؟', { takes: 1 })
  const first = performance.now() - began
  step('said')
  await goftar.addVoice('copy', speech.blob())
  const again = performance.now()
  step('voice')
  const copied = await goftar.say('فردا<break time="700ms"/> می‌بینمت.', { voice: 'copy', takes: 1 })
  const second = performance.now() - again
  step('copied')
  const slow = await goftar.follow('سلام! حالت چطوره؟', speech, { speed: 0.8 })
  step('slow')
  const heard = await goftar.transcribe(speech.wav())
  step('heard')
  const added = (await goftar.voices()).filter((voice) => voice.added).map(({ name }) => name)
  await goftar.download({ languages: ['fa'] })
  const text = 'یه روز سرد بود. برف هم می‌اومد. همه خونه بودن.'
  const sentences = []
  for await (const part of goftar.stream(text, { takes: 1 })) sentences.push(part.words.length)
  const live = []
  const asked = performance.now()
  for await (const part of goftar.stream(text, { check: false })) live.push([Math.round(performance.now() - asked), part.samples.length])
  for await (const _ of goftar.stream(text, { check: false })) break
  step('streamed')
  const running = failed(goftar.say('سلام'))
  goftar.close()
  return {
    sentences, live, wrong, first, second, added, seen, gpu: !!(await navigator.gpu?.requestAdapter()), heard: heard.text, report: speech.report, words: speech.words,
    seconds: speech.seconds, slower: slow.seconds, copied: { words: copied.words, report: copied.report }, stopped: await running, closed: await failed(goftar.voices()),
  }
}

const profile = mkdtempSync(join(tmpdir(), 'goftar-browser-'))
const browser = spawn(chrome, ['--headless=new', '--remote-debugging-port=0', `--user-data-dir=${profile}`, '--enable-unsafe-webgpu', '--no-first-run', 'about:blank'])
try {
  const debugging = await new Promise((resolve, reject) => {
    browser.once('error', reject)
    browser.stderr.on('data', (told) => {
      const found = /ws:\/\/([^/]+)\//.exec(told)
      if (found) resolve(found[1])
    })
  })
  let page
  for (let i = 0; i < 50 && !page; i++) {
    page = (await (await fetch(`http://${debugging}/json`)).json()).find(({ type }) => type === 'page')
    if (!page) await wait(100)
  }
  const socket = new WebSocket(page.webSocketDebuggerUrl)
  await new Promise((resolve) => (socket.onopen = resolve))
  const told = []
  const until = async (is) => {
    const last = Date.now() + SECONDS * 1000
    while (!told.some(is)) {
      if (Date.now() > last) throw new Error(`No answer in ${SECONDS} s: ${JSON.stringify(told.slice(-3))}`)
      await wait(50)
    }
    return told.find(is)
  }
  socket.onmessage = ({ data }) => {
    const one = JSON.parse(data)
    told.push(one)
    if (one.method === 'Runtime.consoleAPICalled') console.log(...one.params.args.map(({ value, description }) => value ?? description))
  }
  const send = (id, method, params = {}) => socket.send(JSON.stringify({ id, method, params }))
  send(1, 'Runtime.enable')
  send(2, 'Page.navigate', { url: address })
  for (let id = 100, there = false; !there; id++) {
    await wait(100)
    send(id, 'Runtime.evaluate', { expression: 'location.href + document.readyState' })
    there = (await until((one) => one.id === id)).result.result?.value === `${address}complete`
  }
  send(3, 'Runtime.evaluate', { expression: `(${scenario})()`, awaitPromise: true, returnByValue: true })
  const { result } = await until(({ id }) => id === 3)
  assert.ok(!result.exceptionDetails, result.exceptionDetails?.exception?.description)
  const got = result.result.value
  console.log(JSON.stringify(got, null, 1))
  assert.equal(got.wrong, 'GoftarError: <foo> is not supported')
  assert.ok(got.report.sound)
  assert.deepEqual(got.sentences, [4, 3, 3])
  assert.ok(got.live.length > 6)
  assert.match(got.heard, /حالت چطوره/)
  assert.equal(got.words.length, 3)
  assert.ok(got.slower > got.seconds)
  assert.deepEqual(got.added, ['copy'])
  assert.ok(got.copied.words[1].start - got.copied.words[0].end > 0.5, 'the break is there')
  assert.equal(got.seen[0][0], got.seen[0][1])
  assert.match(got.stopped, /closed/)
  assert.match(got.closed, /closed/)
  console.log('ok')
} finally {
  browser.kill()
  server.close()
  await wait(500)
  rmSync(profile, { recursive: true, force: true, maxRetries: 10, retryDelay: 200 })
}
process.exit()
