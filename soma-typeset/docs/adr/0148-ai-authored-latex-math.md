# ADR-0148: AI-authored LaTeX math in Markdown

Status: Accepted — 2026-12-11
Related: ADR-0026 (display math), ADR-0027 (inline math), ADR-0070
(Math v2), ADR-0147 (DocIR punctuation normalisation)

## Context

Models increasingly emit Markdown with LaTeX delimiters and a small logical
vocabulary rather than plain `$...$`. A typical answer contains:

```markdown
企业有 \(K\)，但不满足：

\[
D \Leftarrow K \land A \land O \land F \land S \land R
\]

\[
\boxed{\text{企业更懂行业为真；企业能自己做出来为假。}}
\]
```

The Markdown front end already recognised `\(...\)` and `\[...\]`; the failure
was downstream. `\land` and `\nRightarrow` were unknown commands, so the whole
display formula fell back to its literal source, and `\boxed` did not exist at
all. Long `\text{...}` callouts also had no way to wrap: a generated sentence in
a box ran straight through the right margin.

## Decision

- Map the logical vocabulary models actually use: `\land`/`\wedge`,
  `\lor`/`\vee`, `\lnot`/`\neg`, `\nRightarrow`, `\nLeftarrow`,
  `\nLeftrightarrow`, `\implies`, `\impliedby`, `\iff`, `\therefore`,
  `\because`, `\mapsto`, `\longmapsto`, `\varnothing`, `\top`, `\bot`,
  `\vdash`, `\dashv`, `\models`, `\oplus`, `\otimes`, `\odot`.
- Add `\boxed{...}` and `\fbox{...}` as a first-class `Node::Boxed`. The frame
  is four `MathRule` rectangles; it inherits `\fboxsep`/`\fboxrule`
  proportions (0.293 em / 0.039 em at the current size).
- A `\boxed{\text{...}}` whose body is a single text run wraps at the display
  measure. The wrapper is greedy, prefers spaces in a Latin run, otherwise
  breaks between Han characters, keeps a closing mark off the next line's head
  and an opening mark off the current line's tail, and left-aligns the lines
  inside the frame.
- A display formula that is still wider than the measure after wrapping is
  re-laid at the largest size that fits, down to half the requested size. TeX
  would overfull the line; generated `\text` chains should not.
- `MathStyle` gains `max_width: Option<Width>`. Only
  `soma_layout::math::display_with_width` sets it; inline math keeps the
  unbounded path and remains a breakable object atom.

## Consequences

- The sample above parses as one display formula with `⇐ ∧`, a `⇏` relation,
  and a framed sentence; nothing falls back to source text.
- A long boxed conclusion wraps to two or three lines inside one frame instead
  of crossing the margin. The frame participates in the formula's height and
  depth, so pagination sees the real box.
- A wide unboxed formula shrinks slightly; ordinary formulas keep their size.
  Page counts stay stable because no existing sample formula exceeds the
  measure.
- No template, DocIR, cost-model, or `rulesVersion` change. The new syntax is
  math-adapter-only.

## Alternatives

- **Leave `\boxed` as a transparent group.** Rejected: the frame is the reason
  models use it; dropping it changes the meaning of the output.
- **Let long boxes overfull like TeX.** Rejected: a model-generated sentence is
  not a hand-tuned formula, and an output that crosses the margin looks broken.
- **Break at every character including Latin words.** Rejected for the first
  choice: the wrapper prefers spaces when a line contains Latin, so
  `AI native` stays intact.
- **Give inline math a max width too.** Rejected for now: inline formulas are
  already split at relations/binaries by `display_inline_parts`; adding a
  second scaling rule there would fight the line breaker.
