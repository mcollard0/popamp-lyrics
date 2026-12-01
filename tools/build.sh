#!/usr/bin/env bash
set -euo pipefail
root=$( cd -- "$( dirname -- "${BASH_SOURCE[0]}" )/.." && pwd );
cargo test --locked --manifest-path "$root/Cargo.toml";
cargo build --locked --release --target wasm32-unknown-unknown --manifest-path "$root/Cargo.toml";
runtime="$root/dist/lyrics";
mkdir -p "$runtime/panel";
install -m644 "$root/plugin.toml" "$runtime/plugin.toml";
install -m644 "$root/panel/panel.toml" "$runtime/panel/panel.toml";
install -m644 "${CARGO_TARGET_DIR:-$root/target}/wasm32-unknown-unknown/release/popamp_lyrics.wasm" "$runtime/plugin.wasm";
printf 'Ready: %s\n' "$runtime";
