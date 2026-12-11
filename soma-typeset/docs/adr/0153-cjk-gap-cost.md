# ADR-0153: Price the CJK gap a line asks for

Status: Accepted — 2026-12-12
Related: ADR-0112 (short non-final lines), ADR-0115 (presets), ADR-0152
(cap justification at the declared stretch budget)

## Context

ADR-0152 stopped the justifier from drawing Han gaps wider than their
declared 1/32 em. The fourth ordered-list item of the one-page conclusion
then broke after `compression +` and ended 10 em short: the next unbreakable
unit is the identifier `boundary_deviation`, about 10.5 em, and the line has
only 10.05 em left. The line is admitted through the emergency stage, whose
3 em `emergency_stretch` makes the ratio look acceptable, but the drawn boxes
stop at the declared budget, so the reader sees a large hole.

The cost model treated that hole as nearly free. Badness prices the *ratio*
`deficit / (stretch + emergency_stretch)`; a deficit that the boundary glue
cannot actually fill still scores like a merely loose line. The kernel also
had no way to tell a CJK/CJK gap from a CJK/Latin gap: `BoundaryRole` only
carried `Plain` and `CjkLatin`, and the deviation term intentionally ignores
Han gaps. A pure-CJK line could therefore lean on Han-gap stretch (or, after
ADR-0152, on the white space that replaces it) without the DP pricing the
choice.

## Decision

- `BoundaryRole` gains `CjkGap`. `soma-rules` tags the automatic gap between
  two CJK atoms when it carries `CJK_GAP_STRETCH`; a punctuation edge (which
  has no glue) stays `Plain`, and a CJK/Latin seam stays `CjkLatin`. The
  kernel still does not inspect scripts; it prices the tag.
- `CostParams` gains `cjk_gap` and `FeatureFlags` gains `cjk_gap`.
  `default-v1` sets the weight to `2_000` and the flag to `true`; every
  preset inherits both.
- The term prices the opening a line **asks** of its Han gaps, not only the
  part the renderer draws. For a justified line with a positive adjustment
  `D`, gap stretch `G`, total boundary stretch `S`, emergency stretch `E`
  (only in the fallback stage) and `n` stretchable Han gaps:

  ```text
  open  = D * G / (S + E)          # total opening, width units
  cost  = weight * open^2 / (n * EM^2) = weight * n * (open/(n*EM))^2
  ```

  The emergency stretch belongs in the budget because that is the budget the
  cost model judges the line against; the term then measures the same request
  badness sees, expressed as Han-gap opening. The formula is integer
  (`i128`, clamped to `i64`), quadratic in the opening, and zero for a
  compressed or ragged line, a line with no Han gap, or a zero weight.
- `LineTrace` carries the per-line charge for calibration and diagnostics. The
  canonical line JSON and the layout schema are unchanged.
- `model_version` moves 8 → 9: the term changes costs and, where two
  arrangements are within its range, the chosen break. Every `paramHash`
  moves.

## Calibration

The weight is deliberately below the price of splitting an identifier. In the
motivating item, breaking after `boundary_` (a `WORD_BREAK_PENALTY` of 3000)
would shrink the hole to about 5 em; at weight 2,000 that arrangement is still
about 70 cost units more expensive than the hole, so the identifier stays
whole. The term is not a lever for forcing token splits.

At 2,000 the one-page sample changes one break in its introduction: the line
now ends at `LayoutResult`, keeping `浏览器` together and putting `移动端` on
the next line. The real corpus (`corpus/zh`) keeps its page and line counts
(`ALL,44,599,1141`) and loses one fitness jump (4 → 3, in `interview`): the
term prefers a break whose Han gaps need less opening.

## Consequences

- A line that fills itself with spaces or Latin gaps is unaffected; only
  Han-gap opening is priced. Normal Han-only lines pay well under one cost
  unit; a line that asks for tenths of an em per gap pays hundreds.
- The fourth item still ends short. With the identifier kept whole, no break
  can fill the measure: the next unit does not fit, and every earlier break
  makes the hole larger. The term makes that arrangement cost what it looks
  like instead of hiding it in the emergency budget.
- A template or engine file cannot set the weight; presets remain the only
  cost contract (ADR-0115). Tuning means a new preset and a new ADR.
- `LineTrace.cjk_gap` and the `soma-eval inspect` column expose the charge;
  the canonical result and renderers are untouched.

## Alternatives

- **Price only the drawn opening (capped by ADR-0152).** Rejected: the drawn
  amount saturates at `G` and is the same for a line 1 em short and one 10 em
  short, so the DP could not tell them apart. The hole would stay invisible to
  the cost model.
- **Price the unabsorbed white space directly.** Rejected as the primary
  quantity: it is a line-level hole, not a gap property, and it would charge
  a ragged Latin line for the same geometry. The Han-gap request isolates the
  part of the deficit the gap layer is being asked to absorb.
- **Raise the weight until the identifier splits.** Rejected: it trades a
  visible hole for a broken copyable token (ADR-0152, ADR-0111). The weight is
  calibrated to stay below `WORD_BREAK_PENALTY`.
- **Make inline-code spaces stretchable.** Rejected in ADR-0152 and still
  rejected: it hides the slack inside the code run and makes the expression
  loose.

## Alignment

- Code: `crates/soma-core/src/ir.rs` (`BoundaryRole::CjkGap`),
  `crates/soma-core/src/breaker.rs` (`Shaped::cjk_gap_request`,
  `cjk_gap_cost`, `eval_line`), `crates/soma-core/src/params.rs`
  (`CostParams::cjk_gap`, `FeatureFlags::cjk_gap`, `model_version` 9),
  `crates/soma-rules/src/lib.rs` (`normal_boundary`).
- Tests: `crates/soma-core/src/breaker.rs` (cost shape, trace, the
  break-trade fixture), `crates/soma-rules/src/lib.rs` (role tags),
  `crates/soma-core/tests/k1_contract.rs` (frozen table), corpus report.
- Docs: `docs/params.md` (weight, dimension, `modelVersion`),
  `docs/template.md` §7 (what the term does to a capped line).
