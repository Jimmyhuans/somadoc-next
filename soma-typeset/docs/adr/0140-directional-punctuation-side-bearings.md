# ADR-0140: Directional punctuation side bearings

Status: Accepted — 2026-12-10
Related: ADR-0036 (line-edge trim), ADR-0124 (pair gap), ADR-0138
(straight quotes), ADR-0139 (line-wide squeeze)

## Context

ADR-0139 gave every punctuation–text boundary the same quarter-em ink gap.
That made the squeeze visible, but removed the mark's direction: an opening
quote had as much air on the side of the enclosed text as outside it, and a
comma looked equally attached to both clauses. Readers could no longer see
which side of a quotation or clause a mark belonged to.

Chinese punctuation is drawn asymmetrically inside its em box:

- `“ ‘ （ 《` carry their ink on the **right** and leave the blank on the
  left;
- `” ’ ） 》` carry their ink on the **left** and leave the blank on the right;
- `， 。 ？ ！ ： ； 、` carry their ink on the left and leave the blank on the
  right.

The blank is the mark's breathing side. In typography this is the mark's
**side bearing** (侧空), and the direction is what groups `“引文”` or makes a
comma belong to the clause before it.

## Decision

`soma-rules::blank_side` classifies the blank side of a mark: `Open` → left,
`Close` / `Middle` → right, `Dash` / `None` → no side. A punctuation–text
boundary then chooses its target from the side that faces the text:

| Side facing text | Full-width target | Half-width target |
|---|---|---|
| blank | 1/4 em | 1/8 em |
| ink | 1/16 em | 1/32 em |

The squeeze is still written into `Boundary::pair_squeeze` and subtracted from
`natural(i, j)` before the breaker evaluates the line; the line-edge trim and
the punctuation-pair targets are unchanged. `rulesVersion` moves 7 → 8.

The marker-column pin now also absorbs the one-unit rounding drift it produces:
the first text box is aligned to the wrap column, and if that would push the
last box past the right edge, the unit comes out of the final gap instead of
leaving the first column one unit short.

## Consequences

- `他说：“这是引文。”然后` sets the quotation tight against `这是引文` and
  airy on the outside; the closing `”` hugs the quoted text and leaves the
  breath before `然后`.
- `然后，又` sets the comma tight to `后` and leaves the blank before `又`;
  `吗？当然` does the same for the question mark. The reader can see the
  clause boundary without measuring the gap.
- The Chinese corpus stays at 44 pages and `fitness_jumps` at 3: the tight
  side is already close, so only the blank side moves and the line-breaking
  landscape stays stable. A 1/3 em blank side was rejected — it produced 65
  jumps on the same corpus.
- Published page counts are unchanged (`capabilities` 2, `welcome` 2,
  `full.tex` 9, `code.pdf` 3, `book.pdf` 11).
- The rule remains `ParamOnly` (`punct.text.gap`); its ratios are starting
  values, not calibrated constants.

## Alternatives

- **Quarter-em on both sides (ADR-0139).** Rejected: it erased the direction
  and made quotes and commas read as centred marks.
- **One-third-em on the blank side.** Rejected on corpus evidence: the extra
  air destabilised line selection (65 fitness jumps) without a visible gain
  at normal reading size.
- **No squeeze at all.** Rejected: it restores the full one-em advance, loses
  the density gain, and leaves punctuation holes larger than the text gaps.
- **Compress only the ink side.** Rejected: the ink side is already tight in a
  real outline, so the rule would do nothing; the blank side is what needs the
  decision.

## Alignment

- Code: `crates/soma-rules/src/lib.rs` (`blank_side`, `punct_text_gap`),
  `crates/soma-layout/src/lib.rs` (`apply_punctuation_spacing`,
  `pin_marker_gap`), `crates/soma-core/src/params.rs` (`rulesVersion` 8).
- Tests: `crates/soma-layout/src/lib.rs` (quote and comma side asymmetry),
  `crates/soma-eval/tests/corpus.rs` (fitness ceiling).
- Docs: `docs/kp-model.md` §3.3, `docs/params.md`, `CHANGELOG.md`,
  `docs/soma-atlas.html`.
