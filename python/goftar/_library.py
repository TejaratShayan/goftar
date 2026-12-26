"""The shared library behind the package, through its C interface (goftar.h)."""

from __future__ import annotations

import ctypes
import json
import os
import sys
from array import array
from pathlib import Path
from typing import Any

_floats = ctypes.POINTER(ctypes.c_float)
Progress = ctypes.CFUNCTYPE(ctypes.c_int, ctypes.c_uint64, ctypes.c_uint64, ctypes.c_void_p)

Hear = ctypes.CFUNCTYPE(ctypes.c_int, ctypes.c_void_p, ctypes.c_void_p)

_FUNCTIONS: dict[str, tuple[Any, list[Any]]] = {
    "version": (ctypes.c_char_p, []),
    "open": (ctypes.c_void_p, [ctypes.c_char_p, ctypes.POINTER(ctypes.c_void_p)]),
    "close": (None, [ctypes.c_void_p]),
    "download": (ctypes.c_void_p, [ctypes.c_void_p, ctypes.c_char_p, Progress, ctypes.c_void_p]),
    "say": (ctypes.c_void_p, [ctypes.c_void_p, ctypes.c_char_p]),
    "stream": (ctypes.c_void_p, [ctypes.c_void_p, ctypes.c_char_p, Hear, ctypes.c_void_p]),
    "follow": (ctypes.c_void_p, [ctypes.c_void_p, ctypes.c_char_p, _floats, ctypes.c_size_t, ctypes.c_uint32]),
    "transcribe": (ctypes.c_void_p, [ctypes.c_void_p, ctypes.c_char_p, _floats, ctypes.c_size_t, ctypes.c_uint32]),
    "add_voice": (ctypes.c_void_p, [ctypes.c_void_p, ctypes.c_char_p, _floats, ctypes.c_size_t, ctypes.c_uint32]),
    "remove_voice": (ctypes.c_void_p, [ctypes.c_void_p, ctypes.c_char_p]),
    "voices": (ctypes.c_void_p, [ctypes.c_void_p]),
    "read_wav": (ctypes.c_void_p, [ctypes.c_char_p, ctypes.c_size_t]),
    "write_wav": (ctypes.c_void_p, [_floats, ctypes.c_size_t]),
    "result_error": (ctypes.c_char_p, [ctypes.c_void_p]),
    "result_json": (ctypes.c_char_p, [ctypes.c_void_p]),
    "result_sound": (ctypes.c_void_p, [ctypes.c_void_p]),
    "result_count": (ctypes.c_size_t, [ctypes.c_void_p]),
    "result_bytes": (ctypes.c_void_p, [ctypes.c_void_p]),
    "result_size": (ctypes.c_size_t, [ctypes.c_void_p]),
    "result_free": (None, [ctypes.c_void_p]),
}


class GoftarError(Exception):
    """What went wrong, in words that can be shown."""


def _find() -> Path:
    if chosen := os.environ.get("GOFTAR_LIBRARY"):
        return Path(chosen)
    name = {"win32": "goftar.dll", "darwin": "libgoftar.dylib"}.get(sys.platform, "libgoftar.so")
    here = Path(__file__).resolve()
    # Beside this file in an installed package, in the build folder of Cargo in the repository.
    places = [here.parent / name, *(parent / "target" / "release" / name for parent in here.parents[2:3])]
    for place in places:
        if place.exists():
            return place
    raise GoftarError(f"{name} is not there. Build it with `cargo build --release`, or give its path in GOFTAR_LIBRARY")


class Library:
    def __init__(self) -> None:
        library = ctypes.CDLL(str(_find()))
        for name, (result, arguments) in _FUNCTIONS.items():
            function = getattr(library, f"goftar_{name}")
            function.restype, function.argtypes = result, arguments
            setattr(self, name, function)

    def __getattr__(self, name: str) -> Any:  # for type checkers: the functions are set above
        raise AttributeError(name)

    def take(self, result: int | None) -> tuple[Any, array[float], bytes]:
        """Copies what a call gave back, and frees it."""
        try:
            if error := self.result_error(result):
                raise GoftarError(error.decode())
            sound = array("f")
            if count := self.result_count(result):
                sound.frombytes(ctypes.string_at(self.result_sound(result), count * 4))
            size = self.result_size(result)
            return json.loads(self.result_json(result)), sound, ctypes.string_at(self.result_bytes(result), size) if size else b""
        finally:
            self.result_free(result)


def request(fields: dict[str, Any]) -> bytes:
    return json.dumps(fields, ensure_ascii=False).encode()


def pointer(samples: array[float]) -> Any:
    return ctypes.cast(samples.buffer_info()[0], _floats)
