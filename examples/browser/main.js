import { Goftar } from 'goftar'

const at = (id) => document.getElementById(id)
const goftar = new Goftar({
  onProgress(done, total) {
    at('bar').hidden = done === total
    Object.assign(at('bar'), { value: done, max: total })
  },
})

let speaker
let speaking = false

/** Plays parts one behind the other, without a gap, while the next ones are being made. */
async function say(text) {
  speaker ??= new AudioContext()
  await speaker.resume()
  let end = speaker.currentTime + 0.1
  for await (const part of goftar.stream(text, { check: false })) {
    if (!speaking) break
    const buffer = speaker.createBuffer(1, part.samples.length, part.rate)
    buffer.copyToChannel(part.samples, 0)
    const source = new AudioBufferSourceNode(speaker, { buffer })
    source.connect(speaker.destination)
    end = Math.max(end, speaker.currentTime)
    source.start(end)
    end += buffer.duration
  }
}

async function run(state, work) {
  at('state').textContent = state
  at('say').disabled = at('file').disabled = true
  try {
    await work()
    at('state').textContent = ''
  } catch (error) {
    at('state').textContent = error.message
  } finally {
    at('say').disabled = at('file').disabled = false
  }
}

at('say').onclick = () =>
  run('ساختن صدا…', async () => {
    speaking = true
    at('stop').disabled = false
    await say(at('text').value).finally(() => (speaking = false))
  })
at('stop').onclick = async () => {
  speaking = false
  at('stop').disabled = true
  await speaker?.close()
  speaker = undefined
}
at('file').onchange = ({ target }) =>
  run('گوش دادن…', async () => {
    at('heard').textContent = (await goftar.transcribe(target.files[0])).text
  })
