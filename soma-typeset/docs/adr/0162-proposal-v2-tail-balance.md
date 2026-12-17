# ADR-0162: Proposal v2 balances the short-tail charge with word prices

Status: Accepted — 2026-12-18
Related: ADR-0115 (proposal-v1), ADR-0126 (CJK word prices), ADR-0112
(short-line charging), ADR-0069 (superseded only for the CLI default)

## Context

The default Studio sample's first paragraph exposed a cost-balance bug in
`proposal-v1`. Its `short_last_threshold = 8em` and
`short_last_scale = 2_000_000` make every em missing from the final line cost
250,000. A break inside a common CJK word costs only 250 (`CJK_WORD_BREAK_PENALTY`
after `break_penalty = 100`). The dynamic program therefore preferred:

```
…右侧是同 / 一份内容…不需要服务 / 器参与计算。
```

to the natural word-boundary breaks:

```
…右侧是同一份 / 内容…不需要服务器参与 / 计算。
```

The first choice split `同一份` and `服务器`, and left the two justified lines
5.1 pt and 3.4 pt short of the right edge because their stretch budget was
already exhausted. The short-tail penalty was doing its job, but was three
orders of magnitude larger than the word and line terms it competes with.

## Decision

Add `proposal-v2` as a new preset and make it the shared default for the CLI,
automation, Studio and built-in `examples/templates/proposal.engine`:

- It is `proposal-v1` with the same `tolerance = 1_500`, same
  `short_last_threshold = 8em`, and same all-other costs.
- `short_last_scale` changes from `2_000_000` to `1_500`. An empty 8 em tail
  costs 1,500 (150 line costs), and one missing em costs 187.5 — below the 250
  price of a common CJK word break. Short tails are still charged; they no
  longer override natural word boundaries or full justification.
- `soma-engine` recognizes `proposal-v2`; `proposal-v1` stays selectable and
  unchanged for pinned documents and comparisons.
- The CLI, automation and Studio all use `proposal-v2` when no `--engine` /
  engine file is given; `--engine` or `preset: latex-v1` still selects LaTeX
  article behaviour (ADR-0069). This removes the previous two-standard split
  where the browser used a proposal preset and the CLI kept `latex-v1`.

No rule table, line-break algorithm, model version or template changes.

## Consequences

- `welcome.md`'s first paragraph now breaks as
  `…右侧是同一份 / 内容…不需要服务器参与 / 计算。`; the first two lines reach
  the 523.4 pt right edge instead of leaving a 5 pt hole, and `同一份` /
  `服务器` stay whole. The last line is the complete word `计算。`.
- The tail term remains useful: a 1-character tail still costs about 1,312
  (vs 0 at 8 em), while a 5-character tail costs about 560.
- `proposal-v2` has a new `paramHash`; `proposal-v1`, `book-v1`, `publish-v1`
  and `latex-v1` hashes are unchanged.
- Page counts stay: `docs/capabilities.md` 2, `examples/book/welcome.md` 3,
  `examples/book/full.tex` 9, the two proposal samples 11/11.
- Studio and CLI fallback presets and `examples/templates/proposal.engine`
  all name `proposal-v2`; automation's default session summary also reports
  `proposal-v2`; documentation lists both proposal presets and the explicit
  `latex-v1` path.

## Alternatives considered

- **Drop `short_last_scale` for the Studio.** Rejected: very short tails would
  become free; `proposal-v2` keeps the 8 em window and a meaningful charge.
- **Raise `CJK_WORD_BREAK_PENALTY` only.** Rejected: it would need to exceed
  250,000 to compete with the old tail term, which would distort every other
  Chinese paragraph and widen the rules change.
- **Lower `short_last_threshold` to 3em (book-v1).** Rejected: it loses the
  proposal-specific concern with 5–8 character tails; keeping 8em and changing
  the scale preserves the intent without the dominance.
- **Change `proposal-v1` in place.** Rejected: preset ids are pinned data and
  paper documents/tests compare against v1's hash.
