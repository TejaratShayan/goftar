# Node.js and TypeScript

```bash
npm install https://github.com/TejaratShayan/goftar/releases/download/v0.1.0/goftar-0.1.0.tgz
```

Node.js 20 or newer. The package has its types with it and is an ES module.

```ts
import { Goftar, GoftarError } from 'goftar'

const goftar = new Goftar() // or { models: 'D:/models', offline: true }
await goftar.download({ languages: ['fa'], onProgress: (done, total) => console.log(done / total) }) // optional

const speech = await goftar.say('سلام! حالت چطوره؟', { mood: 'happy', takes: 3 })
await speech.save('hello.wav') // speech.wav() gives the bytes, speech.samples the floats
if (!speech.report.sound) console.log('listen to it:', speech.report.heard)

await goftar.addVoice('sara', 'sara.wav')
await goftar.say('بس کن!', { voice: 'sara', pitch: 1, speed: 1.1 })

const { text, words } = await goftar.transcribe('meeting.wav')
await goftar.transcribe({ samples, rate: 16000 }, { language: 'en' }) // Float32Array, mono

const better = await goftar.follow('صبر کن<break time="1s"/> من هم میام.', 'other.wav', { speed: 0.9 })
goftar.close()
```

While it is still being made, sentence by sentence, or with `check: false` within a third of a second ([what differs](reference.md#streams)):

```ts
for await (const part of goftar.stream(longText, { takes: 1 })) play(part.samples) // leaving the loop stops the rest
```

Speech is made in a thread of its own, so the event loop goes on. Make one `Goftar` when the program starts:

```ts
import { createServer } from 'node:http'

createServer(async (request, response) => {
  const text = new URL(request.url!, 'http://x').searchParams.get('text') ?? ''
  try {
    const speech = await goftar.say(text, { markup: false }) // tags of strangers are read as text
    response.setHeader('content-type', 'audio/wav').end(speech.wav())
  } catch (error) {
    response.writeHead(400).end(error instanceof GoftarError ? error.message : 'failed')
  }
}).listen(8080)
```

[examples/node](../examples/node/server.mjs) is such a server whose speech plays while it is being made.

`download` takes a `signal` to stop it. In a bundler for the server, leave `goftar` and `koffi` out of the bundle (`external`), because they load a library beside them.

[All wishes, tags and the report](reference.md) · [In the browser](browser.md)
