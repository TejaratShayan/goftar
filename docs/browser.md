# Browser

The [package for Node.js](node.md) works in the browser too; bundlers choose the right part. The models run in a worker of the page. **Nothing that is said or written is sent anywhere.**

```ts
import { Goftar } from 'goftar'

const goftar = new Goftar({ onProgress: (done, total) => (bar.value = done / total) })
const speech = await goftar.say('سلام! حالت چطوره؟')
new Audio(URL.createObjectURL(speech.blob())).play()

const recording = file.files[0] // any sound that the browser can play
console.log((await goftar.transcribe(recording)).text)
await goftar.addVoice('me', recording)
```

`for await (const part of goftar.stream(text, { check: false })) …` gives the sound while it is being made ([what differs](reference.md#streams)); [examples/browser](../examples/browser/main.js) plays it with Web Audio.

Without a bundler, serve the folder `dist` of the package and `import { Goftar } from './goftar/browser.js'`.

- **Download:** about 530 MB for one language, once; then the browser keeps it. Ask people before you start it: `await goftar.download({ languages: ['fa'], onProgress, signal })`. Stopping a download closes this `Goftar`; make a new one to try again.
- **Vite** needs `optimizeDeps: { exclude: ['goftar'] }`, or it loses the worker during development.
- **Speed:** with WebGPU it uses the graphics card. The one inside of a laptop processor needed longer to make a text than to play it, so a stream had gaps. Without it, it works on one processor core, which is far slower.
- **Memory:** well over 1 GB. That is too much for many phones.
- **Address:** the page needs `https` or `localhost`; otherwise the files are not kept.
- **Your own server for the models:** `new Goftar({ models: '/models' })`, with the folders `pokka` and `tinyasr` as they are in `~/.goftar/models`. Mind that you then distribute [TinyASR, which is GPL-3.0](../NOTICE.md).
- **Content security policy:** allow `worker-src 'self'`, `script-src 'self' 'wasm-unsafe-eval'` and `connect-src https://huggingface.co https://*.hf.co https://raw.githubusercontent.com`.

`voices()` and `removeVoice()` return promises here; the rest is the same as in Node.js. [All wishes, tags and the report](reference.md)
