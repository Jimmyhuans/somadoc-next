# ADR-0144: Centred display blocks, ragged left-aligned lines and code wrapping

Status: Accepted — 2026-12-10
Related: ADR-0090 (Rust-book code panel), ADR-0131 (diagram fallback),
ADR-0143 (body tracking)

## Context

Two display blocks behaved unlike their content:

- A block quote was indented on both sides but inherited the body's
  justification; the user wanted the quote as a centred block with centred
  text.
- A code block was a full-measure panel whose source lines were never broken
  (`width: 1000em`). The user wanted a centred panel, left-aligned code
  inside it, and long code lines to wrap.

Wrapping alone exposed a breaker gap: a left-aligned paragraph still used the
justified line model. Code lines have spaces but no stretchable glue, so every
internal candidate was rejected and the paragraph kept one overfull line.

## Decision

### Typography

- Plex sets `blockQuote { align: center }`; the existing 2 em insets centre the
  block and the text lines centre inside it.
- Plex sets `codeBlock { indent-left: 2em; indent-right: 2em }`. Layout now
  honours those insets: the panel is `content_width - insets`, placed at
  `inset_left`, and the inner text width is the panel width minus padding.
  Code stays `align: left` inside the frame.

### Breaker

- Add `LineEnd::Ragged` for a non-final line of a left-aligned paragraph. It
  is neither stretched nor charged `short_last`; it only has to fit.
- `end_kind` returns `Ragged` for internal ends when the paragraph is
  `Align::Left`; the final line stays `ParagraphEnd` but skips `short_last`
  for left alignment.
- Code lines are broken with `GreedyMode::Furthest` at the panel's inner
  width: the furthest space that fits is the correct break for code. A token
  wider than the panel still falls through the emergency/overfull ladder.
- `modelVersion` moves 7 → 8. The justified body path is unchanged.

## Consequences

- A code panel is visibly centred; code inside starts at the panel's left
  padding and long source lines wrap at spaces.
- A block quote is centred as a block and its lines are centred.
- `code.pdf` stays 3 pages, `full.tex` 9, `capabilities.md` 2, `welcome` 2,
  the proposals 10/10 and `book.pdf` 11.
- Unbreakable tokens longer than the panel still overrun (emergency); a
  character-level fallback for code tokens is a later option, not part of this
  decision.

## Alternatives

- **Keep the full-measure panel.** Rejected: the frame is not centred and a
  background block spanning the whole measure dominates the page.
- **Justify code lines.** Rejected: code has no stretchable glue; justification
  either fails or inserts arbitrary gaps between tokens.
- **Break code inside identifiers at every character.** Rejected for now:
  copyability and readability; spaces and separators are the breakpoints, and
  only a token that cannot fit at all uses the overfull fallback.
- **Keep the optimal K-P path for left-aligned text.** Rejected: its
  feasibility model assumes stretchable glue; ragged line ends are the correct
  model.

## Alignment

- Code: `crates/soma-core/src/breaker.rs` (`LineEnd::Ragged`, `end_kind`,
  greedy), `crates/soma-layout/src/lib.rs` (`code_item` insets and greedy
  wrapping, `pin_marker_gap` unaffected), `crates/soma-core/src/params.rs`
  (`modelVersion` 8), `examples/templates/plex.yaml` (quote centre, code
  insets).
- Tests: `crates/soma-layout/tests/a6_blocks.rs` (centred panel, wrapping,
  quote centring), `crates/soma-core/src/breaker.rs` (left-aligned code
  wraps), `crates/soma-rules/tests/code_lines.rs` (spaces are breakable).
- Docs: `docs/template.md` §11, `CHANGELOG.md`, `docs/params.md`.
