# /// script
# requires-python = ">=3.10"
# dependencies = ["sounddevice"]
# ///
"""Says what you type while it is still being made.

Install goftar as docs/python.md tells, then `pip install sounddevice` and `python talk.py`.
"""

import sounddevice

from goftar import RATE, Goftar, GoftarError

with Goftar() as goftar, sounddevice.RawOutputStream(samplerate=RATE, channels=1, dtype="float32") as speaker:
    print("Type a sentence, or nothing to end.")
    while text := input("> ").strip():
        try:
            for part in goftar.stream(text, check=False):
                speaker.write(part.samples.tobytes())
            speaker.write(bytes(RATE))  # a quarter of a second, so that the end is not held back
        except GoftarError as error:
            print(error)
