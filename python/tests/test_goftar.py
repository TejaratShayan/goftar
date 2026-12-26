import os
from pathlib import Path

import pytest

from goftar import RATE, Goftar, GoftarError, Sound, version


def test_mistakes_are_told_before_anything_is_loaded(tmp_path: Path) -> None:
    assert version().count(".") == 2
    with Goftar(models=tmp_path, offline=True) as goftar:
        for text, told in {"<foo>سلام": "<foo> is not supported", "؟": "no word", "سلام": "is missing in"}.items():
            with pytest.raises(GoftarError, match=told):
                goftar.say(text)
        with pytest.raises(GoftarError, match="takes must be"):
            goftar.say("سلام", takes=99)
        assert "fa" in [voice.name for voice in goftar.voices()]
        with pytest.raises(TypeError, match="rate"):
            goftar.transcribe([0.0, 0.1])


def test_a_stream_tells_mistakes_before_its_first_part(tmp_path: Path) -> None:
    with Goftar(models=tmp_path, offline=True) as goftar:
        mistakes = {"takess": {"takess": 1}, "pitch needs whole": {"check": False, "pitch": 2}, "is missing in": {}}
        for told, wishes in mistakes.items():
            with pytest.raises(GoftarError, match=told):
                next(goftar.stream("یه روز سرد بود. برف هم می‌اومد.", **wishes))


@pytest.mark.skipif("GOFTAR_MODELS" not in os.environ, reason="GOFTAR_MODELS is not set")
def test_a_stream_gives_sentences_or_what_was_just_made() -> None:
    text = "یه روز سرد بود. برف هم می‌اومد. همه خونه بودن."
    with Goftar() as goftar:
        sentences = list(goftar.stream(text, takes=1))
        assert [len(part.words) for part in sentences] == [4, 3, 3]
        live = list(goftar.stream(text, check=False))
        assert len(live) > 6
        assert abs(sum(part.seconds for part in live) - sum(part.seconds for part in sentences)) < 3
        whole = Sound(sum((part.samples for part in live), live[0].samples[:0]))
        assert "برف" in goftar.transcribe(whole).text
        for _ in goftar.stream(text, takes=1):
            break  # the rest is not made
        assert goftar.voices()


def test_a_closed_one_is_not_used() -> None:
    goftar = Goftar()
    goftar.close()
    goftar.close()
    with pytest.raises(GoftarError, match="closed"):
        goftar.voices()


@pytest.mark.skipif("GOFTAR_MODELS" not in os.environ, reason="GOFTAR_MODELS is not set")
def test_says_hears_copies_a_voice_and_follows_a_text(tmp_path: Path) -> None:
    with Goftar() as goftar:
        speech = goftar.say("سلام! حالت چطوره؟", takes=1)
        assert speech.report["sound"]
        assert len(speech.words) == 3
        speech.save(tmp_path / "hello.wav")
        assert "حالت چطوره" in goftar.transcribe(tmp_path / "hello.wav").text
        goftar.add_voice("copy", tmp_path / "hello.wav")
        copied = goftar.say('فردا<break time="700ms"/> می‌بینمت.', voice="copy", takes=1)
        assert copied.words[1].start - copied.words[0].end > 0.5
        assert goftar.follow("سلام! حالت چطوره؟", speech, speed=0.8).seconds > speech.seconds
        goftar.remove_voice("copy")
        with pytest.raises(GoftarError, match="There is no voice"):
            goftar.say("سلام", voice="copy")
        seen: list[tuple[int, int]] = []
        goftar.download(lambda *bytes_: seen.append(bytes_), languages=["fa"])
        assert seen[-1][0] == seen[-1][1]
        with pytest.raises(ZeroDivisionError):
            goftar.download(lambda *_: 1 / 0)


def test_a_wav_file_has_the_length_of_the_sound() -> None:
    from array import array

    assert len(Sound(array("f", [0.0] * RATE)).wav()) == 44 + RATE * 2
