# ADR-0133: Flatten CFF charstrings so a subset can drop its subroutines

Status: Accepted — 2026-12-10
Related: ADR-0039 (CFF is embedded CID-keyed), ADR-0046 (original glyph ids are preserved)

## Context

The CFF subset copied every private dict and every local-subr INDEX of the
source face, plus the global-subr INDEX. Only the CharStrings INDEX was
compacted. On the Chinese book sample (Noto Serif CJK SC, face 2) this left a
1.27 MB PDF while Weavon produced 119 KB from the same text.

Measuring the face showed where the bytes were:

| Structure | Size |
|---|---:|
| CharStrings (65,535 programs) | 22.0 MB |
| Global subrs | 25 KB |
| FD 3 local subrs (2,007 programs) | 37 KB |
| FD 11 local subrs (24,759 programs) | 575 KB |
| FD 12 local subrs (26,089 programs) | 422 KB |
| 15 other font dicts | < 10 KB |

The retained glyph programs were already compact — roughly a few hundred
kilobytes. The remaining megabyte was subroutine data addressed by the
*source* glyphs, and the FDArray/Private blob had to stay byte-identical
because the programs still called those subrs.

## Decision

- **Flatten every retained charstring.** The existing Type 2 interpreter is
  run over each kept program; it already inlines `callsubr`/`callgsubr`,
  expands `seac`, and re-emits the outline. The flattening pass appends
  `endchar` and records the result. Hints (`hstem`/`vstem`/`hintmask`) are
  dropped, as they already were for `seac` expansion.
- **Rebuild private dicts without `Subrs`.** Each Private DICT is copied entry
  by entry so real-number operands keep their original encoding; only the
  `Subrs` entry is omitted. The Font DICT's `Private` size and offset are
  rewritten for the new blob.
- **Replace the global-subr INDEX with an empty INDEX.** Nothing references it
  after flattening, and the Top DICT size calculation stays exact because
  every patched offset is a fixed five-byte integer.
- **Keep the verbatim path as a fallback.** If any retained program uses a
  Type 2 construct the interpreter rejects, the whole face falls back to the
  previous behavior: original programs, source private/subr region, source
  global subrs. A font that used to render must not fail because of an
  optimisation.
- **No layout or hash change.** Glyph ids, the charset, `/W`, `ToUnicode` and
  the content stream are untouched. On the benchmark book all seven pages are
  pixel-identical between the old and new subset, and the canonical JSON hash
  is unchanged.

## Consequences

- The Chinese benchmark PDF drops from 1.27 MB to 143 KB (Noto Serif CJK SC,
  seven pages), close to Weavon's 119 KB, and render time drops from ~105 ms to
  ~39 ms because the font program is smaller.
- Flattened programs are individually larger (each inlines the subrs it calls)
  but there are only a few hundred of them, so the total is smaller than
  keeping every subr of the 65,535-glyph source.
- Hint removal is invisible in the vector output; all sampled pages are
  pixel-identical at 110 dpi. A rasteriser may choose slightly different stem
  snapping at very small sizes, which is acceptable for an embedded PDF font.
- The fallback keeps unsupported CFFs working at the old size. Its existence
  is intentional: the subsetter must not turn a rendering success into a
  `PdfError`.
- The module's earlier claim that "the private/subr blob is the remaining CFF
  size item" is no longer true for flattened faces and has been removed.
