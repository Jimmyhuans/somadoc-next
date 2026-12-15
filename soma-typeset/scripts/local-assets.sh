#!/bin/sh
# Assemble the static fonts browser-local mode expects under dist/fonts/v2.
#
#   bash scripts/local-assets.sh
#
# Faces are discovered with `fc-match`; override one with SOMA_PLEX_REGULAR,
# SOMA_SERIF_REGULAR, SOMA_MONO_REGULAR, SOMA_MATH_FACE (and the matching
# _BOLD variables). Requires `pyftsubset` (pip install fonttools). The CJK
# faces are GB2312
# levels 1+2 (6 763 characters), following the huans somadoc lab: the proof and
# PDF share the same files, so exporting does not download a second face and no
# coverage check is needed. Characters outside GB2312 render as empty boxes.
set -eu
cd "$(dirname "$0")/.."

DIST=crates/soma-studio-ui/dist
PYFTSUBSET=${PYFTSUBSET:-pyftsubset}

if [ ! -f "$DIST/index.html" ]; then
    echo "dist/index.html is missing; run trunk build in crates/soma-studio-ui first" >&2
    exit 1
fi
if ! command -v "$PYFTSUBSET" >/dev/null 2>&1; then
    echo "pyftsubset not found; pip install fonttools" >&2
    exit 1
fi

PLEX_REGULAR=${SOMA_PLEX_REGULAR:-}
if [ -z "$PLEX_REGULAR" ]; then
    PLEX_REGULAR=$(fc-match -f '%{file}' 'IBM Plex Sans SC' 2>/dev/null || true)
fi
PLEX_BOLD=${SOMA_PLEX_BOLD:-}
if [ -z "$PLEX_BOLD" ]; then
    PLEX_BOLD=$(fc-match -f '%{file}' 'IBM Plex Sans SC:style=Bold' 2>/dev/null || true)
fi
MONO_REGULAR=${SOMA_MONO_REGULAR:-}
if [ -z "$MONO_REGULAR" ]; then
    MONO_REGULAR=$(fc-match -f '%{file}' 'Noto Sans Mono' 2>/dev/null || true)
fi
MONO_BOLD=${SOMA_MONO_BOLD:-}
if [ -z "$MONO_BOLD" ]; then
    MONO_BOLD=$(fc-match -f '%{file}' 'Noto Sans Mono:style=Bold' 2>/dev/null || true)
fi
MATH=${SOMA_MATH_FACE:-}
if [ -z "$MATH" ]; then
    MATH=$(fc-match -f '%{file}' 'New Computer Modern Math' 2>/dev/null || true)
fi
SERIF_REGULAR=${SOMA_SERIF_REGULAR:-}
if [ -z "$SERIF_REGULAR" ]; then
    SERIF_REGULAR=$(fc-match -f '%{file}' 'Source Han Serif SC' 2>/dev/null || true)
fi
SERIF_BOLD=${SOMA_SERIF_BOLD:-}
if [ -z "$SERIF_BOLD" ]; then
    SERIF_BOLD=$(fc-match -f '%{file}' 'Source Han Serif SC:style=Bold' 2>/dev/null || true)
fi
for file in "$PLEX_REGULAR" "$PLEX_BOLD" "$MONO_REGULAR" "$MONO_BOLD" "$MATH" "$SERIF_REGULAR" "$SERIF_BOLD"; do
    [ -f "$file" ] || { echo "missing $file (set SOMA_PLEX_REGULAR / SOMA_SERIF_REGULAR)" >&2; exit 1; }
done

mkdir -p "$DIST/fonts/v2"

# GB2312 levels 1+2, the CJK punctuation blocks, ASCII and the characters the
# template/lab copy needs. This is the lab's `subset-cjk.py` charset.
python3 - <<'PY'
from pathlib import Path
chars = set()
for hi in range(0xB0, 0xF8):
    for lo in range(0xA1, 0xFF):
        try:
            chars.add(bytes([hi, lo]).decode('gb2312'))
        except UnicodeDecodeError:
            continue
chars.update(chr(cp) for cp in range(0x20, 0x7F))
chars.update(chr(cp) for cp in range(0x3000, 0x3040))
chars.update(chr(cp) for cp in range(0xFF00, 0xFFF0))
chars.update('–—‘’“”…·×÷±≈≤≥≠→←↑↓∞∑∫√°′″€£¥©®™§¶•◦')
chars.update('熵侘寂拓扑网格排版')
Path('/tmp/soma-gb2312.txt').write_text(''.join(sorted(chars)), encoding='utf-8')
print(f'charset: {len(chars)} characters')
PY

CJK='--text-file=/tmp/soma-gb2312.txt'
SUBSET='--layout-features=kern,liga,vert,vrt2,palt,halt --name-IDs=* --name-legacy --name-languages=* --drop-tables+=DSIG --no-hinting --recalc-bounds --recalc-average-width --notdef-outline'
LATIN='U+0020-007E,U+00A0-00FF,U+2010-2027,U+2030-205E,U+20AC,U+2116,U+2122,U+2212,U+2260,U+2264,U+2265'

# shellcheck disable=SC2086
"$PYFTSUBSET" "$PLEX_REGULAR" $CJK $SUBSET --output-file="$DIST/fonts/v2/IBMPlexSansSC_Regular.ttf"
# shellcheck disable=SC2086
"$PYFTSUBSET" "$PLEX_BOLD" $CJK $SUBSET --output-file="$DIST/fonts/v2/IBMPlexSansSC_Bold.ttf"
# The serif pair backs the novel/essay template. It is fetched only when the
# selected template asks for `family: serif`.
# shellcheck disable=SC2086
"$PYFTSUBSET" "$SERIF_REGULAR" $CJK $SUBSET --output-file="$DIST/fonts/v2/SourceHanSerifCN_Regular.otf"
# shellcheck disable=SC2086
"$PYFTSUBSET" "$SERIF_BOLD" $CJK $SUBSET --output-file="$DIST/fonts/v2/SourceHanSerifCN_Bold.otf"
# shellcheck disable=SC2086
"$PYFTSUBSET" "$MONO_REGULAR" --unicodes="$LATIN" $SUBSET --output-file="$DIST/fonts/v2/NotoSansMono-Regular.ttf"
# shellcheck disable=SC2086
"$PYFTSUBSET" "$MONO_BOLD" --unicodes="$LATIN" $SUBSET --output-file="$DIST/fonts/v2/NotoSansMono-Bold.ttf"
cp "$MATH" "$DIST/fonts/v2/NewCMMath-Regular.otf"
# The browser proof renders math through this copy of the math face: the same
# outlines plus Private Use Area cmap entries for every vertical design
# variant, so a display integral, delimiter or radical draws its actual
# variant glyph instead of a scaled base glyph. The PDF still fetches
# NewCMMath-Regular.otf and resolves variants from the MATH table. The hash
# and stride must match soma_math::PREVIEW_VARIANT_MULTIPLIER and
# PREVIEW_VARIANT_STRIDE (crates/soma-math/src/lib.rs).
PYFT_PYTHON="$(dirname "$PYFTSUBSET")/python"
[ -x "$PYFT_PYTHON" ] || PYFT_PYTHON=python3
"$PYFT_PYTHON" - "$MATH" "$DIST/fonts/v2/NewCMMath-Preview.otf" <<'PY'
import sys

from fontTools.ttLib import TTFont

src, dst = sys.argv[1], sys.argv[2]
font = TTFont(src)
math = font["MATH"].table
cmap = font.getBestCmap()
reverse = {}
for codepoint, name in cmap.items():
    reverse.setdefault(name, codepoint)
coverage = math.MathVariants.VertGlyphCoverage.glyphs
constructions = math.MathVariants.VertGlyphConstruction
stride = 12
multiplier = 1946948887
added = {}
for name, construction in zip(coverage, constructions):
    codepoint = reverse.get(name)
    if codepoint is None:
        continue
    slot = ((codepoint * multiplier) & 0xFFFFFFFF) >> 23
    records = construction.MathGlyphVariantRecord
    if len(records) > stride:
        raise SystemExit(f"{name}: {len(records)} variants exceed stride {stride}")
    for index, record in enumerate(records):
        glyph = record.VariantGlyph
        if isinstance(glyph, int):
            glyph = font.getGlyphOrder()[glyph]
        pua = 0xE000 + slot * stride + index
        if pua in added and added[pua] != glyph:
            raise SystemExit(f"preview variant slot collision at U+{pua:04X}")
        added[pua] = glyph
for table in font["cmap"].tables:
    if table.format == 4 and table.platformID in (0, 3):
        table.cmap.update(added)
    elif table.format == 12:
        table.cmap.update(added)
font.save(dst)
print(f"math preview: {len(added)} variant code points -> {dst}")
PY
cp examples/book/welcome.md "$DIST/welcome.md"

du -sh "$DIST/fonts/v2"
ls -lh "$DIST/fonts/v2"
