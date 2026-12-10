# ADR-0145: Mixed-width marks and the minimum outside breath

Status: Accepted — 2026-12-10
Related: ADR-0139 (line-wide squeeze), ADR-0140 (directional side
bearings), ADR-0142 (quote breathing)

## Context

The directional model assumed every mark carried a full-width bearing. A
straight ASCII quote or an ASCII bracket does not: its advance is narrow and
its ink is nearly centred. Two consequences showed up in a Chinese sentence
with source quotes:

- `。”` was classified as a **half-width pair** because the quote was narrow,
  even though the period is full-width. The half-width cap (`1/8 em`) left the
  closing quote visibly away from the period.
- `"那` had a natural blank of only about `1/8 em`; the half-width breath
  target was the same, so nothing was added. The quote looked glued to the
  following character instead of belonging to the period.

The full-width period should set the budget even when the other glyph is
half-width, and a blank side must be able to **gain** space, not only lose it.

## Decision

- For a punctuation pair, `full_width` is true when **either** mark is a
  full-width mark (previously both had to be).
- For punctuation–text adjacency, `full_width` is true when the mark is
  full-width **or** the text side is Han.
- If the measured gap on a **blank** side is below the target, the layout adds
  the difference as fixed `Glue::width` (`target - gap`). The tight side still
  only squeezes; it never gains width.
- `rulesVersion` moves 9 → 10. The justified body path and the line model are
  unchanged.

## Consequences

- A closing straight `"` after a full-width period is pulled onto the period
  with the full tight target; the following Han character gets a full
  third-em outside breath.
- A straight opening quote after `：` gets the full outside breath, while the
  first enclosed character stays tight.
- Full-width curly quotes and `（）` are unchanged; they already carry the
  full bearing.
- The Chinese corpus stays at 44 pages with four fitness jumps. The published
  samples keep their page counts (`full.tex` 9, `code.pdf` 3, `capabilities`
  2, `welcome` 2, proposals 10/10, `book.pdf` 11).

## Alternatives

- **Rewrite straight quotes to curly quotes.** Rejected for this change: it
  alters the text (and must be disabled in code/math), whereas the spacing
  rule can stay in the layout seam. A smart-quote front end remains possible
  later.
- **Keep the `both` test for full width.** Rejected: it treats a full-width
  period as half-width whenever the neighbouring glyph is narrow, which is
  exactly the reported bug.
- **Only squeeze, never widen.** Rejected: a narrow mark has less bearing than
  the target; without adding width it stays glued to the next character.
- **Widen all punctuation.** Rejected: full-width marks already have the
  bearing; adding more would open holes between ordinary Chinese characters.

## Alignment

- Code: `crates/soma-layout/src/lib.rs` (`apply_punctuation_spacing` full-width
  test and `extra_width`), `crates/soma-core/src/params.rs`
  (`rulesVersion` 10).
- Tests: `crates/soma-layout/src/lib.rs` (straight quote outside breath),
  `crates/soma-rules/tests/quotes.rs` (orientation).
- Docs: `docs/kp-model.md` §3.3, `docs/params.md`, `CHANGELOG.md`.
