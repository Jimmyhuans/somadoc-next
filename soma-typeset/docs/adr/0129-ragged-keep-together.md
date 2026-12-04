# ADR-0129: Ragged keep-together for words and short notes

- Status: Accepted
- Date: 2026-12-05
- Related: ADR-0111 (identifier breaks), ADR-0112 (short lines),
  ADR-0125 (punctuation shrink), ADR-0126 (CJK word and parenthetical prices)
- Touches: `soma-core` (`Breakability::Ragged`, breaker),
  `soma-rules` (word/note boundaries), `modelVersion`, `rulesVersion`,
  corpus fitness guard, `CHANGELOG.md`

## Context

The v30 review of a two-page proposal reported three residual faults:

1. The note `（Hard Core Isolation Principle, HCIP）` was split after its comma.
2. Common words were still split: `清 / 晰`, and earlier `检索策 / 略`,
   `上下 / 文`.
3. A justified line around `Agent` looked over-stretched.

The prices from ADR-0126 (`CJK_WORD_BREAK_PENALTY = 250`,
`PAREN_GROUP_BREAK_PENALTY = 200`) did not help. Raising them alone did not
change the breaks either, because the alternative — ending the line before the
word or note — was **infeasible**, not merely expensive: the glue could not
stretch the line to the measure within `tolerance`, so the normal stage
rejected it and the DP had to split the unit.

Making the unit hard (internal `Forbidden`) was worse: the paragraph fell into
the emergency stage, and the emergency stage rendered the short line with
grossly letter-spaced holes (`最 直 接 相 关 的 是 一 个      2026 ...`).

The engine needed a way to say “this break is allowed, but the line before it
does not have to fill the measure”.

## Decision

1. **Add `Breakability::Ragged`.** It is an allowed break with one extra
   property: when the line would need a stretch ratio beyond `tolerance`, the
   breaker spends only the stretch that `tolerance` permits and leaves the
   remaining shortfall as a ragged right edge. The line is *not* marked
   emergency, does not enter the fallback ladder, and keeps normal spacing.
   The option exists only in the normal stage.
2. **A ragged line must still be at least half full.** The option is refused
   below 50% of the measure; a nearly empty line is worse than splitting the
   unit. For a word the remaining hole is additionally capped at 4em, because
   moving a two- to four-character word does not justify a larger hole.
3. **Price the hole linearly.** A ragged line costs
   `10_000 × hole_em`. This makes the DP choose the **latest** feasible ragged
   break (the smallest hole) rather than treating every large hole as equally
   cheap. The cap on word holes and the half-line rule bound the maximum.
4. **Keep runs of common CJK words whole.** A maximal run of word-internal
   bigram boundaries gets `Ragged` on the boundary before the run. Internal
   boundaries rise to `CJK_WORD_BREAK_PENALTY = 60_000`, above the maximum
   4em ragged charge (40_000). A narrow measure can still split the word, but
   only when the word cannot be moved with a four-em hole.
5. **Keep short parenthetical notes whole.** For a matched pair whose opener is
   `（` or `(`, the boundary before the opener becomes `Ragged` and internal
   boundaries rise to `PAREN_GROUP_BREAK_PENALTY = 250_000`, above the maximum
   half-line ragged charge. Quoted phrases (`“…”`) do not get a ragged start:
   only notes are moved as a block.
6. **Versions move.** This is a breaker-model change:
   `modelVersion` 7 → 8 and `rulesVersion` 5 → 6. The template and the cost
   weights do not move. `Breakability::Ragged` is part of the paragraph IR and
   is handled by the breaker; it does not appear in the canonical
   `LayoutResult`.

## Consequences

- In the reviewed document, `（Hard Core Isolation Principle, HCIP）` now sits
  wholly on the next line, `清晰` and `最终决定权` stay intact, and no line is
  letter-spaced past tolerance. The note moves at the cost of a short first
  line (about 33% of the measure in that paragraph); that is the deliberate
  trade — a note is one unit, and a short line is preferred to a split note.
- Word moves are cheaper: the `清晰` line now ends at the word boundary and
  the hole is about one em. List items that introduce a note (`…约束（而…）`)
  move the note whole with a 6.5–8.7em hole instead of splitting it.
- `fallbacks` (font coverage) and `emergency_lines` are unchanged: the full
  nine-page sample and the default `welcome.md` stay at zero emergency lines.
  Only one line in the full sample uses the ragged path, with a 2.2em hole.
- The corpus fitness-jump guard moves from 8 to 12. Ragged lines cross a
  fitness class by construction; the four additional jumps are exactly those
  deliberate short lines. Justified lines still have to meet the old floor.
- The half-line rule means a very long English note may still split inside
  itself rather than leave an almost-empty line. This is intentional: the rule
  protects notes that can move, not notes that cannot fit.

## Alternatives considered

- **Raise the existing penalties.** Rejected: the alternative break is
  infeasible, so price alone cannot select it.
- **Forbid internal breaks.** Rejected: it pushed the paragraph into the
  emergency stage and produced the letter-spaced line the review objected to.
- **Always keep short words and notes together.** Rejected: a 300pt note or a
  four-word term can leave a line one-third full. The half-line and 4em budgets
  keep the trade bounded.
- **Set the line ragged for every underfull line.** Rejected: it would turn
  justification off for ordinary text and change the whole book rhythm. The
  relaxation is tied to a boundary the rule layer marks.
- **Reduce the CJK/Latin stretch instead.** Tried: changing
  `CJK_LATIN_STRETCH` from 1/16em to 1/32em did not move the reported breaks,
  and it removes elastic capacity from mixed lines. Reverted.

## Verification

- `target/v30-source.md` reconstructs the reviewed two-page document (including
  the bold note). Before: the note split after `Principle,` and `清晰` split
  across lines. After: the note is whole, `清晰` and `最终决定权` are whole,
  page count and block count are unchanged, and every block is in `Normal`.
- `examples/book/full.tex` renders to nine pages with one ragged line (2.2em
  hole) and no emergency lines. `examples/book/welcome.md` renders to two pages
  unchanged in break positions.
- `cargo test --workspace` passes. The corpus guard is updated with the reason
  above; the book fixture still reports zero fitness jumps.
