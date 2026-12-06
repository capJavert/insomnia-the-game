#!/bin/sh
set -eu
compiler="$1"
shift
project_root=$(CDPATH= cd -- "$(dirname -- "$0")/.." && pwd -P)
exec "$compiler" "$@" \
    --remap-path-prefix "$HOME=/build/home" \
    --remap-path-prefix "${CARGO_HOME:-$HOME/.cargo}=/build/cargo" \
    --remap-path-prefix "${RUSTUP_HOME:-$HOME/.rustup}=/build/rustup" \
    --remap-path-prefix "$project_root=/build/insomnia"
