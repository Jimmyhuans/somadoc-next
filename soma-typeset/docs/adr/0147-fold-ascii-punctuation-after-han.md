# ADR-0147: Fold ASCII punctuation after Han in the DocIR normaliser

Status: Accepted — 2026-12-11
Related: ADR-0008 (DocIR), ADR-0025 (LaTeX frontend), ADR-0052 (family-aware
faces), ADR-0139 (line-wide squeeze)

## Context

A Chinese manuscript often arrives with ASCII `, . : ; ! ?` around Han
characters: typed in a code editor, exported from a web form, or copied from a
mixed Markdown/LaTeX source. The compositor then sees a narrow Latin mark, not
a full-width Chinese one. Justification opens a visible hole after the mark,
and the punctuation pair rules cannot give it the Chinese side bearing.

Doing this in layout would be too late: the atom stream has already been built
and the source text is no longer available as text. Doing it in one frontend
would make Markdown and LaTeX disagree.

## Decision

- Add `soma_doc::normalize::fold_cjk_punctuation`: a deterministic pass over
  DocIR that rewrites `,` → `，`, `.` → `。`, `:` → `：`, `;` → `；`, `!` → `！`
  and `?` → `？` **only when the mark follows a Han character**.
- A period is not folded before a digit (decimal points), a colon is not folded
  before `/` or a digit (URLs and clock times), and Latin-only runs are left
  alone.
- The pass skips code, inline/display math, diagrams, raw payloads, link
  `href`s and ruby annotations. It recurses into emphasis, links' labels, list
  items, quotations, table cells, figure/table captions, section titles and
  generated blocks.
- Every frontend calls it before `mark_title_heading` / `renumber`:
  Markdown, HTML (whole document and fragment), LaTeX (block and inline
  fragment), and DOCX. Node spans still point at the bytes the author typed;
  only the text value changes.
- The pass is idempotent. A second run sees no ASCII mark after Han.

## Consequences

- A mixed source such as `中文,English` now sets the comma with the Chinese
  width and bearing; `3.14`, `https://a.b:80`, code and formulas are unchanged.
- No layout parameter, cost model, or template hash moves. Rust tests and the
  corpus keep their page counts because the corpus already uses full-width
  marks.
- Source diagnostics still underline the original bytes, because the pass does
  not rewrite spans.
- Smart quotes stay a separate decision. ADR-0145 explains why straight quotes
  are handled by the spacing seam rather than rewritten in the text.

## Alternatives

- **Fold in the Markdown scanner only.** Rejected: HTML, LaTeX and DOCX would
  still disagree, and embedded LaTeX fragments would bypass it.
- **Fold every ASCII mark, regardless of neighbours.** Rejected: it would turn
  `3.14`, URLs and English prose into Chinese punctuation.
- **Rewrite to curly quotes at the same time.** Rejected for now: quote
  orientation needs a paragraph-level state machine and the existing spacing
  rules already make straight quotes sit correctly.
