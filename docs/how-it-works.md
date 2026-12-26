# How it works

```text
text ──► prepare ──► Pokka ──► take ──► TinyASR ──► compare ──► shape ──► sound, words, report
          spelling    speech    ×n       words       best one    rests, pace,
          numbers,                       and times               tags, pitch,
          tags, IPA                                              level
```

| Folder | What |
|---|---|
| `crates/goftar-core` | the rules, without any model, file or network: text, prosody, sound, the choice of takes |
| `crates/goftar` | the models around it, their download, and the C interface |
| `crates/goftar-web` | the same for WebAssembly, with Pokka on WebGPU |
| `python`, `go`, `dart` | packages over the C interface, each with only what its language needs |
| `js` | one package: over the C interface in Node.js, over WebAssembly in the browser |

Rules live in the core only, so all languages read a text in the same way.

- **Why several takes?** A small model says the same sentence a little differently with each seed, and sometimes badly. Listening to two and keeping the better one costs seconds; a wrong word in a product costs more.
- **Why no longer silence where the voice ran on?** The sound of the two words overlaps there. Silence in the middle of it is heard as a cut.
- **Why TinyASR in a sandbox?** It is GPL-3.0 and published as WebAssembly, so the same file runs on every system, cannot touch anything of the program, and stays a part of its own.
- **Pace** is changed with WSOLA, **pitch** with PSOLA at the periods of the voice, so that the person stays the same.

## Tests

```bash
cargo test -p goftar-core
cargo build --release
cd go && GOFTAR_LIBRARY=../target/release/libgoftar.so go test ./...
cd js && npm install && npm test
cd python && uv run pytest
cd dart && dart test
```

With `GOFTAR_MODELS=~/.goftar/models` they also speak and listen for real. The browser: `crates/goftar-web/build.sh`, then `node js/test/browser.mjs` with `CHROME` set to the program of Chrome.
