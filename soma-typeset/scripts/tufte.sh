#!/bin/sh
# Render the Tufte-style template from examples/templates/tufte.yaml.
#
#   scripts/tufte.sh
#   SOMA_INPUT=examples/book/welcome.md scripts/tufte.sh
#
# The faces and metrics table are the same as the first (Plex) template:
# IBM Plex Sans SC regular/bold, Noto Sans Mono regular/bold and New Computer
# Modern Math, measured by `examples/templates/plex.smt`. The script only
# renders; it does not regenerate the metrics table.
set -eu

cd "$(dirname "$0")/.."
out=examples/templates/out
mkdir -p "$out"

plex=${SOMA_PLEX_REGULAR:-}
if [ -z "$plex" ]; then
    plex=$(fc-match -f '%{file}' 'IBM Plex Sans SC' 2>/dev/null || true)
fi
plex_bold=${SOMA_PLEX_BOLD:-}
if [ -z "$plex_bold" ]; then
    plex_bold=$(fc-match -f '%{file}' 'IBM Plex Sans SC:style=Bold' 2>/dev/null || true)
fi
mono=${SOMA_MONO_REGULAR:-}
if [ -z "$mono" ]; then
    mono=$(fc-match -f '%{file}' 'Noto Sans Mono' 2>/dev/null || true)
fi
mono_bold=${SOMA_MONO_BOLD:-}
if [ -z "$mono_bold" ]; then
    mono_bold=$(fc-match -f '%{file}' 'Noto Sans Mono:style=Bold' 2>/dev/null || true)
fi
math=${SOMA_MATH_FACE:-$(sh scripts/math-face.sh)}

for file in "$plex" "$plex_bold" "$mono" "$mono_bold" "$math"; do
    [ -f "$file" ] || {
        echo "missing a face; set SOMA_PLEX_REGULAR / SOMA_PLEX_BOLD / SOMA_MONO_REGULAR" >&2
        exit 1
    }
done

input=${SOMA_INPUT:-examples/templates/tufte.md}
cargo run --quiet -p soma-cli -- render \
    --input "$input" \
    --template examples/templates/tufte.yaml \
    --metrics examples/templates/plex.smt \
    --format pdf \
    --font "$plex" \
    --font-bold "$plex_bold" \
    --font-sans "$plex" \
    --font-sans-bold "$plex_bold" \
    --font-mono "$mono" \
    --font-mono-bold "$mono_bold" \
    --font-fallback "$plex" \
    --font-math "$math" \
    --out "$out/tufte.pdf"

echo "wrote $out/tufte.pdf"
