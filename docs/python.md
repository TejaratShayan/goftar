# Python

```bash
pip install https://github.com/TejaratShayan/goftar/releases/download/v0.1.0/goftar-0.1.0-py3-none-win_amd64.whl
```

Other systems: `…-py3-none-manylinux_2_35_x86_64.whl`, `…-manylinux_2_35_aarch64.whl`, `…-macosx_11_0_arm64.whl`. The package has no dependencies.

```python
from goftar import Goftar, GoftarError

goftar = Goftar()                                   # or Goftar(models="D:/models", offline=True)
goftar.download(lambda done, total: print(f"{done / total:.0%}"), languages=["fa"])   # optional

speech = goftar.say("سلام! حالت چطوره؟", mood="happy", takes=3)
speech.save("hello.wav")                            # speech.wav() gives the bytes
if not speech.report["sound"]:
    print("listen to it:", speech.report["heard"])
```

**While it is still being made**, sentence by sentence, or with `check=False` within a third of a second ([what differs](reference.md#streams)):

```python
for part in goftar.stream(long_text, takes=1):
    play(part.samples)                              # leaving the loop stops the rest
```

**A voice of your own**, with a clip for a mood:

```python
goftar.add_voice("sara", "sara.wav")
goftar.add_voice("sara", "sara-angry.wav", mood="angry")
goftar.say("بس کن!", voice="sara", mood="angry")
```

**Subtitles** from the times of the words:

```python
for word in speech.words:
    print(f"{word.start:.2f} – {word.end:.2f}  {word.text}")
```

**Speech to text**, of a file, of bytes, or of samples:

```python
goftar.transcribe("meeting.wav").text
goftar.transcribe(samples, rate=16000, language="en")      # a list, an array or a NumPy array of floats, mono
```

**Rests and tags on a recording**, or on the speech of another service:

```python
goftar.follow('صبر کن<break time="1s"/> من هم میام.', "other.wav", speed=0.9).save("better.wav")
```

`numpy.asarray(speech.samples)` makes an array without copying. In a web server make one `Goftar` when it starts; calls release the GIL, so other threads go on. In `asyncio` use `await asyncio.to_thread(goftar.say, text)`.

Examples: [a story with several characters and subtitles](../examples/python/story.py), [say what is typed](../examples/python/talk.py). [All wishes, tags and the report](reference.md)
