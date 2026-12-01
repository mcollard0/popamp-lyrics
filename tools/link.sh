#!/usr/bin/env bash
set -euo pipefail
root=$( cd -- "$( dirname -- "${BASH_SOURCE[0]}" )/.." && pwd );
runtime="$root/dist/lyrics";
destination="${XDG_DATA_HOME:-$HOME/.local/share}/popamp/plugins/lyrics";
test -s "$runtime/plugin.wasm";
mkdir -p "$( dirname -- "$destination" )";
if [[ -e "$destination" || -L "$destination" ]]; then
    if [[ -L "$destination" && "$( readlink -f -- "$destination" )" == "$( readlink -f -- "$runtime" )" ]]; then
        printf 'Already linked: %s\n' "$destination";
        exit 0;
    fi
    printf 'Refusing to overwrite %s\n' "$destination" >&2;
    exit 1;
fi
ln -s -- "$runtime" "$destination";
printf 'Linked: %s -> %s\n' "$destination" "$runtime";
