# ADR-0152: Cap justification at the declared stretch budget

Status: Accepted — 2026-12-12
Related: ADR-0005 (vertical K-P), ADR-0036 (punctuation trim), ADR-0106
(short lines), ADR-0112 (short non-final lines), ADR-0139/0140 (punct
side bearings)

## Context

A one-page summary with a long inline-code expression in its fourth ordered
item exposed a justification failure. The line broke after `compression +`
because the next code token, `boundary_deviation`, did not fit. The line was
135,114 units natural against a 176,297 target: a 41,183-unit (10.05 em)
deficit. Inline code spaces are not stretchable (`Join::Code` uses the
ordinary boundary glue), so the whole deficit went to five CJK/CJK
boundaries in the bold label. Each boundary declared 1/32 em of stretch, but
`distribute` scaled the weights to absorb the full deficit: the rendered
label had 30.4 pt between 10 pt glyphs, about 2 em per gap.

The kernel's `spread` comment already said a line with nothing to stretch is
left short, and that smearing the adjustment would put space between the
letters of a word. The implementation did exactly that whenever the deficit
exceeded the declared budget.

## Decision

- For a positive adjustment, `spread` distributes at most the sum of the
  positive boundary stretch weights. The rest is line-end white space: the
  last box stops before the target, and the line is deliberately underfull.
- A boundary never receives more than its declared share of that budget; a
  zero-stretch boundary stays closed.
- Negative (shrink) distribution is unchanged: an overfull line still
  follows the existing shrink/emergency path.
- `Line::adjustment` remains the **required** adjustment, so the cost,
  badness, diagnostics and JSON still describe the underfull line. The box
  positions carry the capped distribution; they are what the renderers draw.
- No new template property, engine parameter, schema or rules version. The
  `spread` unit test and the vertical-slice invariant are updated: a
  justified line either lands on the target or is short, but never overruns
  it.

## Consequences

- The fourth item's bold label keeps its normal character spacing; the line
  ends short instead of opening 2 em between Han characters. The line break
  is unchanged.
- A justified line with enough stretch still lands exactly on the measure.
  Only lines whose deficit exceeds their declared budget become ragged.
- The Chinese corpus page/line baseline is unchanged; the box geometry of a
  capped line moves, so any visual golden that covers one is updated.
- Inline code keeps fixed internal spaces. Moving the slack into code spaces
  or adding a CJK-gap cost term would be separate policy choices.

## Alternatives

- **Cap only CJK/CJK boundaries.** Rejected: the budget is a general
  boundary property; code spaces already have zero stretch, and special-
  casing CJK would leave the same failure for other scripts.
- **Give inline-code spaces stretchable glue.** Rejected: it hides the slack
  in the code run and makes the expression itself loose.
- **Add a CJK-gap cost term and let the DP choose an earlier break.**
  Deferred: it needs a new weight and calibration. The visual cap fixes the
  legibility failure without changing the chosen break.
- **Break long code tokens at `_` / `+`.** Rejected: it splits identifiers
  and changes copyable source text.
