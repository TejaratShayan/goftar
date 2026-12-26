# What Goftar uses

The code in this repository is under the [Apache License 2.0](LICENSE). It downloads or links these parts, which have licences of their own:

| Part | What for | Licence | How it is used |
|---|---|---|---|
| [Pokka 1.0](https://huggingface.co/bgub/pokka), code | speech | Apache-2.0 | linked (`pokka-core` v1.0.5) |
| Pokka 1.0, model | speech | Apache-2.0 | downloaded at first use |
| Voices of Pokka | the ready voices | `fa`, `en-us-f`, `en-gb-m2`, `en-intl-f`, `en-intl-m`: CC0. `en-us-f2`, `en-us-m`, `en-us-m2`, `en-gb-m`, `en-gb-f`, `en-gb-m3`, `en-au-m`: CC BY 4.0, so name the source, which is in the [list of Pokka](https://huggingface.co/bgub/pokka/blob/main/docs/voice-attribution.md) | downloaded at first use |
| [TinyASR](https://huggingface.co/TelegramMessenger/TinyASR), program and models | recognition | **GPL-3.0** | downloaded at first use, run as a file of its own in a WebAssembly sandbox |

**TinyASR is GPL-3.0.** Goftar does not contain it: it fetches the published files and talks to them through their C interface. If you give your
users TinyASR **together with** your program, for instance in an installer that works without internet, read the GPL-3.0 first; whether
your program then has to be under it as well is a question for a lawyer. With `check: false` speech is made without TinyASR, and it is not
downloaded; rests, tags and word times are then not available.

The Rust, JavaScript, Go, Python and Dart packages that Goftar depends on are listed in the lock files and manifests.
