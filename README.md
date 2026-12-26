# Goftar گفتار

![Goftar: Persian and English speech for your program, on the computer itself](docs/images/hero.png)

Persian and English **text to speech** and **speech to text** for your program, on the computer itself: no server, no key, no price per word.
One engine, the same functions in **Python, Node.js / TypeScript, the browser, Go, Dart / Flutter and C**.

[راهنمای فارسی](README.fa.md) · [Reference of all wishes](docs/reference.md) · [How it works](docs/how-it-works.md)

```python
from goftar import Goftar

with Goftar() as goftar:
    speech = goftar.say('در را باز کرد.<break time="1200ms"/> <prosody rate="70%">هیچ‌کس</prosody> آنجا نبود.')
    speech.save("door.wav")
    print(speech.words)                             # when each word is said
    print(goftar.transcribe("door.wav").text)       # speech to text
```

![The same sentence without and with tags: the silence and the slow word can be seen in the sound](docs/images/control-en.png)

## What it can do

- **Speech that is checked.** Several takes are made, a recogniser listens to each, and the best one is given back, with a [report](docs/reference.md#the-report): what was heard, how exact it is, whether it can be used without listening.
- **Control inside of the text:** silences to the millisecond, pace, pitch and level of single words, emphasis, and exact sounds in IPA, with a [small part of SSML](docs/reference.md#tags-inside-of-a-text).
- **Control of the whole:** pace, words per minute, pitch, loudness in LUFS, rests of a narrator or a character, letters that are drawn out («خیلیییی»).
- **Streams:** sentence by sentence with all of this, or raw from the model with the first sound after [0.3 seconds](docs/reference.md#streams).
- **Any voice** from 3 to 5 seconds of clean speech, and 12 ready ones. One voice may have a clip for each mood.
- **Times of every word**, for subtitles, highlighting or lip movement.
- **`follow`** does the same for a recording, or for the speech of any other service: it places rests, tags, pitch and level on it.
- **Speech to text** in Persian and English, for recordings of any length.

![Several takes are made, a recogniser hears each, and the best one comes with a report](docs/images/checked-en.png)

## Get it

![Python, Node.js, the browser, Go, Dart and C: one engine, the same functions](docs/images/languages-en.png)

The packages are in the [releases](https://github.com/TejaratShayan/goftar/releases). The models, about 530 MB for one language and 560 MB for both, are downloaded at the first use and shared by all programs.

| | Install | Guide |
|---|---|---|
| Python ≥ 3.10 | `pip install` the wheel of your system from the release | [docs/python.md](docs/python.md) |
| Node.js ≥ 20, TypeScript | `npm install https://github.com/TejaratShayan/goftar/releases/download/v0.1.0/goftar-0.1.0.tgz` | [docs/node.md](docs/node.md) |
| Browser | the same package | [docs/browser.md](docs/browser.md) |
| Go ≥ 1.24, no cgo | `go get github.com/TejaratShayan/goftar/go` and `go run github.com/TejaratShayan/goftar/go/cmd/goftar-library@latest` | [docs/go.md](docs/go.md) |
| Dart, Flutter | a git dependency in `pubspec.yaml` | [docs/flutter.md](docs/flutter.md) |
| C and others | `goftar-<system>-<processor>` and [goftar.h](crates/goftar/include/goftar.h) | [docs/c.md](docs/c.md) |

| System | State |
|---|---|
| Windows x64 | tried with real speech in every language above |
| Chrome with WebGPU | tried with real speech |
| Linux x64 and arm64, macOS arm64 | built and tested by GitHub without the models |
| Android arm64 | is built; not tried on a phone yet |
| iOS, Flutter for the web | not supported yet |

[**Example programs**](examples/README.md): a story with characters and subtitles, a speaking web server, a page that works without a server, captions for recordings, and a reading app.

## What to know before you choose it

- **Moods are not acted.** The model reads every text in the manner of the clip. `mood` changes the rests and chooses the clip you gave for it: for an angry voice, add an angry clip.
- The first call loads the models, which takes a second or two on a computer; keep one `Goftar` open. On the computer where it was made (Windows, no graphics card used) a sentence of 4 seconds needs about 3 seconds with one take and 5 with two.
- The ready Persian voice is one, a woman's; the English voices speak Persian too, with an accent.
- The recogniser is under the **GPL-3.0** and is downloaded, not contained. Read [NOTICE.md](NOTICE.md) before you ship it with your program.
- Copy the voice of a person only when they agree.

## Build it yourself

```bash
cargo build --release          # target/release/goftar.dll, libgoftar.so or libgoftar.dylib; every package finds it there
cargo test -p goftar-core      # the tests that need no model
```

The other tests are named in [docs/how-it-works.md](docs/how-it-works.md#tests).

Made by Sajjad Servatjoo. [Apache-2.0](LICENSE); the models have [licences of their own](NOTICE.md).
