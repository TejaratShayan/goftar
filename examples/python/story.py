"""Makes story.wav and story.srt of a story: a line is «name: what they say».

python story.py story.txt
"""

import sys
from array import array
from pathlib import Path

from goftar import RATE, Goftar, Sound

# How each character speaks. A voice of your own: goftar.add_voice("sara", "sara.wav"), then "voice": "sara".
CAST = {
    "راوی": {"teller": True, "words_per_minute": 130},
    "روباه": {"voice": "en-intl-m", "pitch": -1},
    "کلاغ": {"pitch": 3, "mood": "excited"},
}
BETWEEN = 0.5  # seconds between two lines


def clock(seconds: float) -> str:
    whole = round(seconds * 1000)
    return f"{whole // 3_600_000:02}:{whole // 60_000 % 60:02}:{whole // 1000 % 60:02},{whole % 1000:03}"


def main(path: Path) -> None:
    samples = array("f")
    subtitles: list[str] = []
    with Goftar() as goftar:
        for line in path.read_text(encoding="utf-8").splitlines():
            name, colon, text = line.partition(":")
            if not colon:
                continue
            speech = goftar.say(text.strip(), **CAST.get(name.strip(), {}))
            start = len(samples) / RATE
            subtitles.append(
                f"{len(subtitles) + 1}\n{clock(start)} --> {clock(start + speech.seconds)}\n"
                f"{name.strip()}: {' '.join(word.text for word in speech.words)}\n"
            )
            note = "" if speech.report["sound"] else f"   listen to it, this was heard: {speech.report['heard']}"
            print(f"{clock(start)} {name.strip()}{note}")
            samples.extend(speech.samples)
            samples.extend([0.0] * round(BETWEEN * RATE))
    Sound(samples).save(path.with_suffix(".wav"))
    path.with_suffix(".srt").write_text("\n".join(subtitles), encoding="utf-8")


if __name__ == "__main__":
    main(Path(sys.argv[1] if len(sys.argv) > 1 else "story.txt"))
