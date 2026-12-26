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
