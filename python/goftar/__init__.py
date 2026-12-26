"""Persian and English text to speech and speech to text with full control, on the computer itself.

from goftar import Goftar

with Goftar() as goftar:
    goftar.say("سلام! حالت چطوره؟", mood="happy").save("hello.wav")
    print(goftar.transcribe("hello.wav").text)
"""

from __future__ import annotations

import os
from array import array
from collections.abc import Callable, Iterable, Iterator, Mapping
from dataclasses import dataclass
from functools import cache
from pathlib import Path
from queue import SimpleQueue
from threading import Thread
from typing import Any, Literal, Union

from ._library import GoftarError, Hear, Library, Progress, pointer, request

__all__ = ["RATE", "Goftar", "GoftarError", "Language", "Mood", "Sound", "Speech", "Transcript", "Voice", "Word", "version"]

RATE = 24_000
"""Samples a second of every sound that Goftar gives back."""

Language = Literal["fa", "en"]
Mood = Literal["neutral", "happy", "excited", "angry", "afraid", "sad", "soft"]


@dataclass(frozen=True)
class Word:
    """A word and when it is said, in seconds."""

    text: str
    start: float
    end: float


@dataclass(frozen=True)
class Sound:
    """Mono floats from -1 to 1. ``numpy.asarray(sound.samples)`` makes an array of them without copying."""

    samples: array[float]

    @property
    def rate(self) -> int:
        return RATE

    @property
    def seconds(self) -> float:
        return len(self.samples) / RATE

    def wav(self) -> bytes:
        """A WAV file of 16 bits."""
        library = _library()
        return library.take(library.write_wav(pointer(self.samples), len(self.samples)))[2]

    def save(self, path: str | os.PathLike[str]) -> None:
        Path(path).write_bytes(self.wav())


@dataclass(frozen=True)
class Speech(Sound):
    words: list[Word]
    report: dict[str, Any]
    """What was found out about the take that was chosen; docs/reference.md tells what each field means."""


@dataclass(frozen=True)
class Transcript:
    text: str
    words: list[Word]


@dataclass(frozen=True)
class Voice:
    name: str
    moods: list[Mood]
    """The moods for which it has a clip of its own."""
    added: bool


Audio = Union[str, "os.PathLike[str]", bytes, Sound, Iterable[float]]
"""The path or the bytes of a WAV file, a sound, or samples, for which ``rate`` is needed."""


@cache
def _library() -> Library:
    return Library()


def version() -> str:
    return _library().version().decode()


def _samples(audio: Audio, rate: int | None) -> tuple[array[float], int]:
    if isinstance(audio, Sound):
        return audio.samples, RATE
    if isinstance(audio, (str, os.PathLike)):
        audio = Path(audio).read_bytes()
    if isinstance(audio, bytes):
        library = _library()
        return library.take(library.read_wav(audio, len(audio)))[1], RATE
    if rate is None:
        raise TypeError("samples need their rate, such as rate=16000")
    return audio if isinstance(audio, array) and audio.typecode == "f" else array("f", audio), rate


def _speech(answer: tuple[Any, array[float], bytes]) -> Speech:
    told, samples, _ = answer
    return Speech(samples, [Word(**word) for word in told["words"]], told["report"])


class Goftar:
    """Opens the models when they are first needed, and downloads them (about 560 MB) when they are not there.

    It may be used from several threads; one sentence is made at a time, on all processors.
    """

    def __init__(self, *, models: str | os.PathLike[str] | None = None, offline: bool = False) -> None:
        self._library = _library()
        self._handle = self._library.open(request({"models": models and os.fspath(models), "offline": offline}), None)

    def close(self) -> None:
        """Frees the models. Nothing may be running."""
        handle, self._handle = self._handle, None
        self._library.close(handle)

    def __enter__(self) -> Goftar:
        return self

    def __exit__(self, *_: object) -> None:
        self.close()

    def __del__(self) -> None:
        if getattr(self, "_handle", None):
            self.close()

    def download(
        self, progress: Callable[[int, int], bool | None] | None = None, *, languages: Iterable[Language] = ("fa", "en")
    ) -> None:
        """Gets the model files for these languages now.

        ``progress`` hears the bytes done and in all, and stops the download by returning False.
        """
        failed: list[BaseException] = []

        def report(done: int, total: int, _: object) -> int:
            try:
                return progress is None or progress(done, total) is not False
            except BaseException as error:  # it may not cross the library, so it is raised again below
                failed.append(error)
                return 0

        result = self._library.download(self._handle, request({"languages": list(languages)}), Progress(report), None)
        try:
            self._library.take(result)
        except GoftarError:
            if failed:
                raise failed[0] from None
            raise

    def say(
        self,
        text: str,
        *,
        voice: str | None = None,
        language: Language = "fa",
        mood: Mood = "neutral",
        teller: bool = False,
        rests: float = 1,
        speed: float | None = None,
        words_per_minute: float | None = None,
        pitch: float = 0,
        loudness: float | None = -18,
        takes: int = 2,
        seed: int = 1,
        pronunciations: Mapping[str, str] | None = None,
        markup: bool = True,
        check: bool = True,
    ) -> Speech:
        """Says a text; docs/reference.md tells what each wish does.

        ``pronunciations`` gives words another spelling, or sounds in IPA: ``{"کدوی": "/kæduje/"}``.
        """
        fields = dict(locals())
        return _speech(self._library.take(self._library.say(self._handle, _wishes(fields))))

    def stream(self, text: str, **wishes: Any) -> Iterator[Speech]:
        """Says a text part by part, so that it can be played while the rest is being made. It takes the wishes of ``say``.

        A part is a sentence with the rest behind it, and the times of its words count from its start. With ``check=False`` the
        parts are what the model has just made, a fraction of a second each. Mistakes in the text are told before the first part.
        """
        fields = {name: value for name, value in wishes.items() if name != "pronunciations"}
        asked = _request({"text": text, **fields}, wishes.get("pronunciations"))
        parts: SimpleQueue[Speech | BaseException | None] = SimpleQueue()
        goes_on = True

        def hear(part: int, _: object) -> int:
            parts.put(_speech(self._library.take(part)))
            return goes_on

        def run() -> None:
            try:
                self._library.take(self._library.stream(self._handle, asked, Hear(hear), None))
                parts.put(None)
            except BaseException as error:  # it is raised where the parts are read
                parts.put(error)

        thread = Thread(target=run, name="goftar", daemon=True)
        thread.start()
        try:
            while (part := parts.get()) is not None:
                if isinstance(part, BaseException):
                    raise part
                yield part
        finally:
            goes_on = False
            thread.join()

    def follow(
        self,
        text: str,
        audio: Audio,
        *,
        rate: int | None = None,
        language: Language = "fa",
        mood: Mood = "neutral",
        teller: bool = False,
        rests: float = 1,
        speed: float | None = None,
        words_per_minute: float | None = None,
        pitch: float = 0,
        loudness: float | None = -18,
        markup: bool = True,
    ) -> Speech:
        """Makes a recording, or the sound of another model, follow its text: rests, drawn-out words, tags, pitch and level."""
        fields = {name: value for name, value in locals().items() if name not in ("audio", "rate")}
        samples, rate = _samples(audio, rate)
        return _speech(
            self._library.take(self._library.follow(self._handle, _wishes(fields), pointer(samples), len(samples), rate))
        )

    def transcribe(self, audio: Audio, *, rate: int | None = None, language: Language = "fa") -> Transcript:
        """Writes down what is said, and when each word is said. Long recordings are fine."""
        samples, rate = _samples(audio, rate)
        call = self._library.transcribe(self._handle, request({"language": language}), pointer(samples), len(samples), rate)
        told = self._library.take(call)[0]
        return Transcript(told["text"], [Word(**word) for word in told["words"]])

    def add_voice(self, name: str, clip: Audio, *, rate: int | None = None, mood: Mood = "neutral") -> None:
        """Makes a voice of 3 to 5 seconds of clean speech of one person. Ask people before you copy their voice."""
        samples, rate = _samples(clip, rate)
        named = request({"name": name, "mood": mood})
        self._library.take(self._library.add_voice(self._handle, named, pointer(samples), len(samples), rate))

    def remove_voice(self, name: str) -> None:
        self._library.take(self._library.remove_voice(self._handle, request({"name": name})))

    def voices(self) -> list[Voice]:
        return [Voice(**voice) for voice in self._library.take(self._library.voices(self._handle))[0]]


def _wishes(fields: dict[str, Any]) -> bytes:
    del fields["self"]
    return _request(fields, fields.pop("pronunciations", None))


def _request(fields: dict[str, Any], pronunciations: Mapping[str, str] | None) -> bytes:
    return request({**fields, "pronunciations": [{"word": word, "use": use} for word, use in (pronunciations or {}).items()]})
