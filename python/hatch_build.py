"""A wheel carries the library of one system, but fits every version of Python: GOFTAR_PLATFORM=win_amd64 uv build --wheel"""

import os
from typing import Any

from hatchling.builders.hooks.plugin.interface import BuildHookInterface


class Hook(BuildHookInterface):
    def initialize(self, version: str, build_data: dict[str, Any]) -> None:
        if platform := os.environ.get("GOFTAR_PLATFORM"):
            build_data["pure_python"] = False
            build_data["tag"] = f"py3-none-{platform}"
