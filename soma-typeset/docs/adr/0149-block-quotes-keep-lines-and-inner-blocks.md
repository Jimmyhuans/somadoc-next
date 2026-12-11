# ADR-0149: Block quotes keep source lines and parse inner blocks

Status: Accepted — 2026-12-11
Related: ADR-0141 (blank quote line starts a paragraph), ADR-0024
(HTML frontend), ADR-0057 (containers indent their children)

## Context

The Markdown front end treated a block quote as one flat paragraph. Two
consequences showed up in real pasted text:

- consecutive `>` lines were joined with a space, so a quoted poem, a table
  row, or an AI answer whose lines carry meaning lost its line structure;
- a GFM table inside a quote was never detected: the `|` lines became literal
  text in the paragraph.

The quote is a container in DocIR (`BlockQuote { blocks }`), so the parser was
throwing away structure the IR already models.

## Decision

- Strip exactly one leading `>` (plus optional indentation and spaces) from each
  quote line into a quote-local `Line`. Its `text` is the content and its
  `offset` is the content's absolute source offset, so table cells and
  paragraphs still point at the bytes the author typed.
- Parse the quote body with the same block detectors as the top level:
  - a `|` row followed by a delimiter row becomes `Block::Table`;
  - a list marker becomes `Block::List`;
  - everything else becomes a paragraph.
- A table inside a quote is its own formatting context: the quote's left/right
  indent is not carried into the cell paragraph (the cell width is already the
  measure), and the table's natural column widths are computed as if it were
  top-level.
- Consecutive non-blank quote lines inside one paragraph are joined with `\n`,
  which `parse_inlines` turns into a hard line break. A blank `>` line still
  starts a new paragraph (ADR-0141's stanza rule).
- A `> > text` line is still a literal `> text` inside the quote; nested quotes
  are not introduced by this change.

## Consequences

- A quoted poem, a quoted table, or an AI answer with one idea per line keeps
  every source line when rendered.
- Prose that was wrapped at 80 columns inside a quote now hard-breaks at those
  source line ends. This is the deliberate trade: a quote is treated as
  line-oriented. A long prose quote should be written as one source line (or
  use a blank `>` line for a new paragraph).
- Tables inside quotes use the same natural-width/column-share rules as
  top-level tables. Cell spans point into the original `>` lines.
- The quote container's `NodeMeta` span still covers the whole quoted block.
- No template or layout change; the page count of existing samples is
  unchanged because their quotes are one line.

## Alternatives

- **Keep soft line joins and require two spaces for a hard break.** Rejected:
  the user's quote rows and poetry do not carry trailing spaces; Markdown's
  hard-break marker is invisible and easy to lose when copying.
- **Only parse tables, leave line joins unchanged.** Rejected: the table rows
  would still be indistinguishable from prose, and the requested quote line
  structure would remain lost.
- **Reconstruct a Markdown string and re-parse it recursively.** Rejected:
  spans would shift; the quote-local `Line` list keeps source offsets exact.
