# Reference

All languages have the same functions and the same wishes. Names follow the habits of each language: `words_per_minute` in Python and C, `wordsPerMinute` in TypeScript and Dart, `WordsPerMinute` in Go.

## Functions

| Function | Gives |
|---|---|
| `say(text, wishes)` | a sound of 24 kHz, the [times of its words](#words) and a [report](#the-report) |
| `stream(text, wishes)` | the same [part by part](#streams), to be played while the rest is being made |
| `follow(text, recording, wishes)` | the same for a sound that exists already |
| `transcribe(recording, language)` | the text and the times of its words |
| `add_voice(name, clip, mood)` | a voice of a recording; kept until the program ends |
| `remove_voice(name)`, `voices()` | |
| `download(languages, progress)` | gets the model files now instead of at the first use; can be stopped, and goes on where it was |

One `Goftar` can be used from several threads. It makes one sentence at a time, on all processors, so more of them do not make it faster.

## Wishes

| Name | Default | What it does |
|---|---|---|
| `voice` | `fa`, for English `en-us-f2` | the name of a [voice](#voices) |
| `language` | `fa` | `fa` or `en`: how numbers and marks are read, and what the recogniser listens for |
| `mood` | `neutral` | `neutral`, `happy`, `excited`, `angry`, `afraid`, `sad`, `soft`. Chooses the clip of the voice that was added for this mood, and makes rests shorter (excited, angry ×0.8) or longer (sad, soft ×1.25). It does **not** make the model act |
| `teller` | `false` | a narrator rests longer than a character in a dialogue |
| `rests` | `1` | how long rests at marks are, from 0 (as the model made them) to 3; 1.4 sounds deliberate |
| `speed` | – | 0.5 to 2, at the same pitch. Without it the pace stays as the model made it |
| `words_per_minute` | – | the fastest reading that is accepted; a faster take is slowed down, to 0.7 at most. Texts of one or two words are left alone |
| `pitch` | `0` | −12 to 12 semitones. The voice stays the same person; up to 3 sounds natural |
| `loudness` | `-18` | LUFS of the result, with peaks held below clipping; −16 suits podcasts. Nothing (`null`, `None`, `KeepLoudness`) leaves the level alone |
| `takes` | `2` | how many good takes are compared, 1 to 20. Up to 3 more are made when some are not good. Time grows with it |
| `seed` | `1` | the same text, wishes and seed give the same speech on the same computer; another seed gives another reading |
| `pronunciations` | – | words and how to say them, for every place where they stand: another spelling («کَدو») or [sounds](#sounds-in-ipa) (`/kæduje/`) |
| `markup` | `true` | whether tags in the text are commands. Turn it off for texts of strangers |
| `check` | `true` | whether the recogniser listens to the takes. Without it speech is made faster and TinyASR is not needed, but there are no word times, rests stay as they are and tags are not followed |

A wish that is not known or out of range is an error that says what is allowed.

`follow` ignores `voice`, `takes`, `seed` and `check`.

## Streams

`stream` takes the wishes of `say` and gives sounds one after another. Played without a gap they are the whole text.

| | `check: true` (default) | `check: false` |
|---|---|---|
| A part is | a sentence, with the rest behind it | what the model has just made, about a third of a second |
| Checked, best of several takes | yes | no, one take |
| Tags | all; a tag around several sentences keeps them in one part | only `<phoneme>`, and `<break>` between two sentences |
| `speed`, `words_per_minute`, `pitch` | yes | refused |
| `loudness` | yes, for every sentence | as the model makes it |
| `words` | yes, counted from the start of the part | none |
| First sound of a short text, on the computer where it was made | 1.5 s with one take, 5 s with two | 0.3 s |

- Sentences of one or two words come together with their neighbour.
- A mistake in the text or in a wish is told before the first part.
- Whoever stops reading stops the work: at once with `check: false` (in the browser after the sentence), otherwise after the sentence.
- With `check: true` a computer without a graphics card may need longer for a sentence than it takes to play the one before. Then a rest gets longer; ask for `takes: 1`, or wait for two parts before you start.

## Tags inside of a text

They are a small part of SSML. A tag that is not listed here, or not closed, is an error.

| Tag | Does |
|---|---|
| `<break time="800ms"/>`, `<break time="1.5s"/>` | exactly this silence, up to 30 s |
| `<break strength="weak"/>` | `none` 0, `weak` 0.2 s, `medium` 0.5 s, `strong` 0.8 s, `x-strong` 1.2 s |
| `<prosody rate="70%">…</prosody>` | the pace of these words: a percentage, a number, or `x-slow`, `slow`, `medium`, `fast`, `x-fast` |
| `<prosody pitch="-2st">…</prosody>` | semitones, a percentage (`+10%`), or `x-low`, `low`, `medium`, `high`, `x-high` |
| `<prosody volume="-6dB">…</prosody>` | decibels, or `x-soft`, `soft`, `medium`, `loud`, `x-loud` |
| `<emphasis>…</emphasis>` | slower and louder; `level` is `strong`, `moderate`, `reduced` or `none` |
| `<phoneme ph="kæduje">کدوی</phoneme>` | the [sounds](#sounds-in-ipa) of one word |
| `<speak>`, `<p>`, `<s>` | allowed, without an effect |

`rate`, `pitch` and `volume` may stand together in one tag. To write the characters themselves use `&lt;` and `&amp;`.

## What happens without tags

- Numbers are said in words (Persian).
- The rest after a sentence, a question, a comma or «…» gets a natural length, longer before «ولی», «ناگهان» and the like.
- Letters that are written several times («خیلیییی», «سلاااام») are drawn out, and calls («وای!») a little.
- The end of a trailing sentence («…») slows down.

A silence is only made longer where the voice really stopped; where it ran through a full stop, the report counts a `missed_rests` instead of cutting into a word. A `<break>` is always made.

## Sounds in IPA

`æ e o ɒ i u p b t d k ɡ ɢ ʔ f v s z ʃ ʒ x h m n l r j tʃ dʒ`. Usual other ways to write them are understood: `a` for `æ`, `ɑ` or `â` for `ɒ`, `g` for `ɡ`, `q` or `ɣ` for `ɢ`, `ʧ`, `ʤ`, `ɾ`; length and stress marks are ignored. A word with any other sign is read as it is written.

Pokka knows phonemes of English and French only, so these are the closest ones, and rarely sound better than a good spelling. Try the short vowels first: «کَدو».

## Voices

`fa` (woman), and English ones that can also speak Persian with an accent: `en-us-f`, `en-us-f2`, `en-us-m`, `en-us-m2`, `en-gb-f`, `en-gb-m`, `en-gb-m2`, `en-gb-m3`, `en-au-m`, `en-intl-f`, `en-intl-m`. The words `m` and `f` tell men from women.

For a voice of your own give **3 to 5 seconds** of one person who speaks in the manner you want: near the microphone, without music, echo or silence at the start. Only the first 5 seconds are used. The voice copies the manner too, so a calm clip gives a calm reading.

## Words

`text`, `start` and `end` in seconds of the finished sound, one for each word of the **text** (not of what was heard). They are as exact as the recogniser, a few hundredths to about a tenth of a second.

## The report

| Field | Meaning |
|---|---|
| `sound` | whether the take can be used without listening: the right words, no hiss, a usual length |
| `accuracy` | how much of what was heard is like the text, 1 is every letter; under 0.9 a take does not count as good |
| `heard` | what the recogniser heard |
| `missed_rests` | ends of sentences that the voice ran through |
| `flat_questions` | questions that sound like plain sentences |
| `hiss` | the model went on with noise |
| `tried`, `seed` | how many takes were made, and the seed of the one that was chosen |
| `speed` | how much its pace was changed |
| `traits` | `pitch` in semitones, and how far pitch and tone wander within the take |
| `warnings` | what could not be done as it was asked |

The recogniser makes mistakes too, mostly in names and rare words. `sound: false` means "listen to this one", not "this is wrong".

## Files

The models are in `~/.goftar/models`, or in the folder of `GOFTAR_MODELS` or of the option `models`. Every file is checked against its SHA-256 when it is downloaded. For computers without internet, copy this folder and open Goftar with `offline`.

`GOFTAR_LIBRARY` is the path of the shared library, for Python, Node.js and Go.

Recordings are read from WAV files of any rate and any number of channels; the browser reads whatever it can play. For other formats convert first, for example `ffmpeg -i in.mp3 out.wav`.
