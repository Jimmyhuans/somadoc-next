#!/bin/sh
# Render the long-form serif page from examples/templates/novel.yaml.
#
#   scripts/novel.sh
#   SOMA_INPUT=examples/book/full.tex scripts/novel.sh
#
# The font faces are discovered with `fc-match`; override any of them with the
# SOMA_* variables. `examples/templates/novel.smt` is committed, so this script
# only renders and does not regenerate the metrics table.
set -eu

cd "$(dirname "$0")/.."
out=examples/templates/out
mkdir -p "$out"

serif=${SOMA_SERIF_REGULAR:-$(fc-match -f '%{file}' 'Source Han Serif SC' 2>/dev/null || true)}
serif_bold=${SOMA_SERIF_BOLD:-$(fc-match -f '%{file}' 'Source Han Serif SC:style=Bold' 2>/dev/null || true)}
plex=${SOMA_PLEX_REGULAR:-$(fc-match -f '%{file}' 'IBM Plex Sans SC' 2>/dev/null || true)}
plex_bold=${SOMA_PLEX_BOLD:-$(fc-match -f '%{file}' 'IBM Plex Sans SC:style=Bold' 2>/dev/null || true)}
mono=${SOMA_MONO_REGULAR:-$(fc-match -f '%{file}' 'Noto Sans Mono' 2>/dev/null || true)}
mono_bold=${SOMA_MONO_BOLD:-$(fc-match -f '%{file}' 'Noto Sans Mono:style=Bold' 2>/dev/null || true)}
math=${SOMA_MATH_FACE:-$(sh scripts/math-face.sh)}

for file in "$serif" "$serif_bold" "$plex" "$plex_bold" "$mono" "$mono_bold" "$math"; do
    [ -f "$file" ] || {
        echo "missing a face; set SOMA_SERIF_REGULAR / SOMA_PLEX_REGULAR / SOMA_MONO_REGULAR" >&2
        exit 1
    }
done

input=${SOMA_INPUT:-examples/book/full.tex}
cargo run --quiet -p soma-cli -- render \
    --input "$input" \
    --template examples/templates/novel.yaml \
    --metrics examples/templates/novel.smt \
    --format pdf \
    --font "$serif" \
    --font-bold "$serif_bold" \
    --font-sans "$plex" \
    --font-sans-bold "$plex_bold" \
    --font-mono "$mono" \
    --font-mono-bold "$mono_bold" \
    --font-fallback "$serif" \
    --font-math "$math" \
    --out "$out/novel.pdf"

echo "wrote $out/novel.pdf"
