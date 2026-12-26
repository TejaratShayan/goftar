// A web server that speaks: open http://localhost:8080, or fetch /speech?text=… for a WAV file that arrives while it is being made.
import { createServer } from 'node:http'
import { Goftar, GoftarError, RATE } from 'goftar'

const PORT = 8080
const MOST = 2000 // letters of one request
const goftar = new Goftar()

const PAGE = `<!doctype html>
<html lang="fa" dir="rtl">
<meta charset="utf-8"><meta name="viewport" content="width=device-width"><title>گفتار</title>
<style>
  body { font: 1.1rem/1.8 system-ui; max-width: 36rem; margin: 3rem auto; padding: 0 1rem }
  textarea, button, audio { font: inherit; width: 100%; box-sizing: border-box; margin-top: 1rem }
</style>
<form>
  <label for="text">چه بگویم؟</label>
  <textarea id="text" rows="5" required>سلام! این صدا همان موقع که ساخته می‌شود پخش می‌شود. لازم نیست منتظر بمانید.</textarea>
  <button>بگو</button>
</form>
<audio controls></audio>
<script>
  document.forms[0].onsubmit = (event) => {
    event.preventDefault()
    const audio = document.querySelector('audio')
    audio.src = '/speech?text=' + encodeURIComponent(document.querySelector('textarea').value)
    audio.play()
  }
</script>`

/** The start of a WAV file whose length nobody knows yet. */
function header() {
  const file = Buffer.alloc(44)
  file.write('RIFF', 0)
  file.writeUInt32LE(0xffffffff, 4)
  file.write('WAVEfmt ', 8)
  file.writeUInt32LE(16, 16)
  file.writeUInt16LE(1, 20)
  file.writeUInt16LE(1, 22)
  file.writeUInt32LE(RATE, 24)
  file.writeUInt32LE(RATE * 2, 28)
  file.writeUInt16LE(2, 32)
  file.writeUInt16LE(16, 34)
  file.write('data', 36)
  file.writeUInt32LE(0xffffffff, 40)
  return file
}
const pcm = (samples) => Buffer.from(Int16Array.from(samples, (x) => Math.max(-1, Math.min(1, x)) * 32767).buffer)

async function speak(text, response) {
  if (!text || text.length > MOST) return response.writeHead(400).end(`text needs 1 to ${MOST} letters`)
  try {
    // Tags of strangers are read as text. With `check: true` every sentence is checked, and the sound starts after the first one.
    for await (const part of goftar.stream(text, { check: false, markup: false })) {
      if (response.destroyed) return // the listener left, so the rest is not made
      if (!response.headersSent) response.writeHead(200, { 'content-type': 'audio/wav' }).write(header())
      response.write(pcm(part.samples))
    }
  } catch (error) {
    console.error(error)
    if (!response.headersSent) response.writeHead(400).write(error instanceof GoftarError ? error.message : 'failed')
  }
  response.end()
}

createServer((request, response) => {
  const url = new URL(request.url, 'http://localhost')
  if (url.pathname === '/speech') return speak(url.searchParams.get('text'), response)
  if (url.pathname === '/') return response.setHeader('content-type', 'text/html').end(PAGE)
  response.writeHead(404).end()
}).listen(PORT, '127.0.0.1', () => console.log(`http://localhost:${PORT}`))
