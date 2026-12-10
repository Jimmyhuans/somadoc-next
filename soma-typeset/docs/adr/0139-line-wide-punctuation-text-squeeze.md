# ADR-0139: Line-wide punctuation–text squeeze

Status: Accepted — 2026-12-10
Related: ADR-0036 (line-edge trim), ADR-0124 (punctuation pair gap),
ADR-0125 (dynamic punctuation shrink), ADR-0126 (CJK word prices),
ADR-0138 (straight quotes and Plex leading)

## Context

The engine already tightened two kinds of punctuation spacing:

- a punctuation pair inside a line (`pair_squeeze`, ADR-0124);
- the mark that lands on a line edge (`trim_left` / `trim_right`, ADR-0036).

A mark followed by ordinary text kept its full side bearing. In a justified
Chinese paragraph that is the common case: every comma, period and colon keeps
roughly half an em of empty advance before the next Han character, while only
the last mark on each line is pulled onto the edge. The result reads unevenly:
the line's right edge is optically flush, but the interior holes stay large and
the breaker cannot fit the extra characters those holes would hold.

The user asked for a global squeeze computed for the whole line rather than a
trim of the final mark alone.

## Decision

Every internal boundary between a punctuation atom and a non-punctuation atom
gets a fixed `pair_squeeze`, measured from the real ink gap and reduced to a
target:

```text
gap = ink_right(left) + ink_left(right)
target = 1/4 em  (full-width mark)
       = 1/8 em  (half-width mark)
cap    = 1/2 em / 1/8 em
pair_squeeze = clamp(gap - target, 0, cap)
```

`soma-layout::apply_punctuation_spacing` writes the value into the existing
`Boundary::pair_squeeze` field, so `natural(start, end)` subtracts the squeeze
of every mark inside the line before the breaker evaluates the line. The K-P
solver therefore chooses breakpoints against the compressed width, not against
the full-width advance and a post-break correction.

The release is ordinary glue: justification redistributes the width the marks
give up across the line, so the measure still ends on the text edge. The
line-edge trim path is unchanged and still runs last; a closing mark on the
edge gives back its remaining bearing.

The rule is `ParamOnly` in the rule table (`punct.text.gap`); its ratio is a
starting value, not a calibrated constant. `rulesVersion` moves 6 → 7.

## Consequences

- A `字，字` sequence now has a quarter-em ink gap on each side of the comma
  instead of a half-em, and the next Han character moves into the freed space.
  The paragraph sets denser without moving the right edge.
- The Chinese corpus sets in 44 pages instead of 47, with 1,140 lines instead
  of 1,213. `jitter_p95` moves 751 → 850‰ and `fitness_jumps` stays at 3, so
  the change does not buy density with visibly uneven line colour. A target of
  1/3 em was rejected: on the same corpus it produced 64 fitness jumps.
- The published samples keep their page counts: `capabilities.md` 2, `welcome`
  2, `full.tex` 9, `code.pdf` 3, `book.pdf` 11.
- The budget is glyph-aware: a mark whose ink sits far from one side gives up
  more than a mark with a smaller side bearing, so different faces keep the
  same optical gap instead of the same numeric advance.
- `LineTrace::pair_squeeze` now counts punctuation–text boundaries as well as
  punctuation pairs. The field remains trace-only and is not part of canonical
  `LayoutResult` bytes.

## Alternatives

- **Apply the squeeze after breaking and re-justify.** Rejected: the same line
  content becomes shorter while the target stays fixed, so the deficit — and
  therefore the stretch ratio — grows by the released width. The line gets
  looser, the opposite of the requested effect.
- **Compress every full-width mark to a half-width advance.** Rejected as a
  default: it is the aggressive end of the style, and on the corpus it raised
  fitness jumps to 64. A glyph-aware target keeps sentence boundaries legible.
- **Only squeeze overfull lines (ADR-0125).** Rejected as the sole policy: most
  justified lines are underfull, so the interior marks never move and the
  user-visible result stays “only the last mark is squeezed”.
- **Leave pair targets and text targets separate.** Rejected: a mark touching a
  Han character is the common boundary; treating it differently from a mark
  touching another mark was the source of the visible hole.

## Alignment

- Code: `crates/soma-rules/src/lib.rs` (`PUNCT_TEXT_TARGET_*`,
  `punct_text_gap`, rule table), `crates/soma-layout/src/lib.rs`
  (`apply_punctuation_spacing`), `crates/soma-core/src/params.rs`
  (`rulesVersion` 7).
- Tests: `crates/soma-layout/src/lib.rs` (quarter-em squeeze on both sides of
  a middle mark), `crates/soma-eval/tests/corpus.rs` (fitness-jump ceiling).
- Docs: `docs/kp-model.md` §3.3, `docs/params.md`, `CHANGELOG.md`,
  `docs/soma-atlas.html`.
