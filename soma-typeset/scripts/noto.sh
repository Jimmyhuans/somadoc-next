#!/bin/sh
# Render the Plex design with a Noto/Source Han fallback instead of the
# (non-redistributed) IBM Plex faces. The template is font-agnostic; this
# script only supplies faces and regenerates the matching metrics table.
#
#   scripts/noto.sh
#
# Override any face with SOMA_NOTO_REGULAR / SOMA_NOTO_BOLD / SOMA_NOTO_MONO /
# SOMA_NOTO_MONO_BOLD / SOMA_PDF_MATH.
set -eu

cd "$(dirname "$0")/.."
out=examples/templates/out
mkdir -p "$out"

regular=${SOMA_NOTO_REGULAR:-$(fc-match -f '%{file}' 'Noto Sans CJK SC' 2>/dev/null || true)}
bold=${SOMA_NOTO_BOLD:-$(fc-match -f '%{file}' 'Noto Sans CJK SC:style=Bold' 2>/dev/null || true)}
mono=${SOMA_NOTO_MONO:-$(fc-match -f '%{file}' 'Noto Sans Mono' 2>/dev/null || true)}
mono_bold=${SOMA_NOTO_MONO_BOLD:-$(fc-match -f '%{file}' 'Noto Sans Mono:style=Bold' 2>/dev/null || true)}
math=${SOMA_PDF_MATH:-$(sh scripts/math-face.sh)}

if [ -z "$regular" ] || [ ! -f "$regular" ]; then
    echo "missing Noto Sans CJK; set SOMA_NOTO_REGULAR" >&2
    exit 1
fi
if [ -z "$bold" ] || [ ! -f "$bold" ]; then
    bold=$regular
fi
if [ -z "$mono" ] || [ ! -f "$mono" ]; then
    echo "missing a monospaced face; set SOMA_NOTO_MONO" >&2
    exit 1
fi
if [ -z "$mono_bold" ] || [ ! -f "$mono_bold" ]; then
    mono_bold=$mono
fi

metrics="$out/noto.smt"
cargo run --quiet --manifest-path tools/metrics-gen/Cargo.toml -- \
    --out "$metrics" \
    --leading 0 \
    --face "sans:normal:$regular" \
    --face "sans:bold:$bold" \
    --face "mono:normal:$mono" \
    --face "mono:bold:$mono_bold" \
    --face "fallback:normal:$regular" \
    --face "math:normal:$math"

cargo run --quiet -p soma-cli -- render \
    --input examples/book/welcome.md \
    --template examples/templates/plex.yaml \
    --metrics "$metrics" \
    --format pdf \
    --font "$regular" \
    --font-bold "$bold" \
    --font-sans "$regular" \
    --font-sans-bold "$bold" \
    --font-mono "$mono" \
    --font-mono-bold "$mono_bold" \
    --font-fallback "$regular" \
    --font-math "$math" \
    --out "$out/noto.pdf"

echo "wrote $out/noto.pdf"
