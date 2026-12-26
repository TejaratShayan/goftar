# Example programs

Each one is small, does something useful and shows one part of Goftar. The models (about 530 MB) are downloaded at the first start.

| Program | What it does | What it shows | Start |
|---|---|---|---|
| [python/story.py](python/story.py) | makes a WAV file and subtitles of a story with several characters | a voice, pitch and rests for each character, tags, times of words | `python story.py story.txt` |
| [python/talk.py](python/talk.py) | says what you type, at once | `stream` without `check` | `uv run talk.py` |
| [node/server.mjs](node/server.mjs) | a small web server with a page; the speech plays while it is being made | `stream` over HTTP | `npm install && node server.mjs` |
| [browser](browser) | speech, and text of recordings, in the page itself; nothing is sent | WebGPU, `stream` with Web Audio, `transcribe`, progress of the download | `npm install && npm run dev` |
| [go/captions](go/captions/main.go) | writes subtitles for a recording | `Transcribe` | `go run ./captions talk.wav` |
| [flutter](flutter) | an app that reads a text aloud and lights up each word | `stream` sentence by sentence, times of words, `download` | see its first lines |

Install the package of your language first: [Python](../docs/python.md), [Go](../docs/go.md). The others get it by themselves.
