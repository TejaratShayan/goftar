#!/usr/bin/env bash
# Builds js/dist/wasm. Needs: rustup target add wasm32-unknown-unknown; cargo install wasm-bindgen-cli --version 0.2.129
set -euo pipefail
cd "$(dirname "$0")/../.."
# Panic messages would otherwise carry the folder names of this computer into the published file.
native() { if command -v cygpath >/dev/null; then cygpath -w "$1"; else echo "$1"; fi; }
flags=(-Ctarget-feature=+simd128 "--remap-path-prefix=$(native "$PWD")=/src"
  "--remap-path-prefix=$(native "${RUSTUP_HOME:-$HOME/.rustup}")=/rustup" "--remap-path-prefix=$(native "${CARGO_HOME:-$HOME/.cargo}")=/cargo")
CARGO_ENCODED_RUSTFLAGS=$(IFS=$'\x1f'; echo "${flags[*]}")
export CARGO_ENCODED_RUSTFLAGS CARGO_TARGET_DIR=${CARGO_TARGET_DIR:-target/web}
cargo build --release --target wasm32-unknown-unknown -p goftar-web
wasm-bindgen "$CARGO_TARGET_DIR/wasm32-unknown-unknown/release/goftar_web.wasm" --target web --out-dir js/dist/wasm
