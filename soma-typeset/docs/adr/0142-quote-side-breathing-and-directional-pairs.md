# ADR-0142: Quote-side breathing and directional pairs

Status: Accepted — 2026-12-10
Related: ADR-0124 (pair gap), ADR-0139 (line-wide squeeze), ADR-0140
(directional side bearings)

## Context

ADR-0140 gave text-adjacent punctuation a direction, but a quote next to
another mark still used the generic pair table: `。”` kept a quarter-em ink
gap, so the closing quote did not hug the sentence-final period, and `：“`
kept the same quarter em on the outside, so the opening quote had no more air
than a comma. The user's reading was precise: the first quote should lean
toward the sentence's first character, the second toward its final period,
and the outside should breathe.

## Decision

Two changes, both on the rules/layout seam:

- A quote or bracket's **blank** side target grows to `1/3 em` (half-width
  `1/6 em`); a middle mark (`，。？！：；、`) keeps `1/4 em` (`1/8`). The ink
  side stays `1/16 em` (`1/32`).
- A punctuation pair that contains an `Open` or `Close` mark is judged by the
  sides that face the gap: if either side is an **ink** side, the target is
  the tight `1/16 em`; if both sides are **blank**, the target is the quote
  breath `1/3 em`; otherwise the pair table still applies.

`rulesVersion` moves 8 → 9. The pair squeeze remains part of `natural(i, j)`.

## Consequences

- `“这是引文。”` now reads `：“` with a third-em outside gap, `“这` tight,
  `。 ”` tight (the closing quote hugs the period), and `” 然` with a
  third-em outside gap.
- `”，` and `”。` are tight (the outer comma/period's ink side wins), while
  `”“` and `：“` breathe because both facing sides are blank.
- The Chinese corpus stays at 44 pages; `fitness_jumps` moves 3 → 4, still
  under the Gate Q ceiling of 8. A uniform `1/3 em` for every mark was
  rejected earlier (65 jumps).
- Published page counts are unchanged.

## Alternatives

- **Keep the pair table for quotes.** Rejected: the closing quote stays a
  quarter em from the period, which is exactly the reported asymmetry.
- **Give every mark `1/3 em` outside.** Rejected: it destabilises line
  selection (65 fitness jumps) and over-opens comma gaps.
- **Use the quote's side only, ignoring the other mark.** Rejected: `”，`
  would open a gap between a closing quote and its comma; the comma's ink side
  should win.

## Alignment

- Code: `crates/soma-rules/src/lib.rs` (`PUNCT_TEXT_QUOTE_BREATHE_*`,
  `ink_side`, `punct_text_gap`), `crates/soma-layout/src/lib.rs`
  (`apply_punctuation_spacing` pair branch), `crates/soma-core/src/params.rs`
  (`rulesVersion` 9).
- Tests: `crates/soma-layout/src/lib.rs` (quote outside/inside, comma sides,
  `。”` pair).
- Docs: `docs/kp-model.md` §3.3, `docs/params.md`, `CHANGELOG.md`.
