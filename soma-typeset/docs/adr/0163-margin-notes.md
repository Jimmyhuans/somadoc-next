# ADR-0163: Margin notes for Tufte-style templates

Status: Accepted — 2026-12-22
Related: ADR-0005 (floats out of scope), ADR-0032 (numbering and front
matter), ADR-0161 (Plex running head), ADR-0162 (proposal-v2)

## Context

A Tufte-style page puts the reading text on a narrow measure and uses the wide
outer column for notes that sit beside the line that calls them. The template
schema can already express the geometry: asymmetric `page.margin-*` plus
`indent-right` on body blocks leaves a right-hand column inside the content
box, while tables, figures and code panels keep the full measure. What the
engine could not do is put anything in that column. Markdown and LaTeX
footnotes all went to the page-bottom area, so the wide right margin was always
empty and a Tufte template was only half a design.

A full float/margin-par system is a much larger change (ADR-0005 deferred
floats). The narrow need is one well-defined note mechanism that reuses the
existing footnote definitions, numbering, marks and text index.

## Decision

Add an optional placement to the existing `footnote:` template section:

```yaml
footnote:
  numbering: document    # unchanged
  placement: margin      # footer (default) | margin
  margin-width: 50mm     # required when placement is margin
```

- **Geometry.** With `placement: margin`, the margin column is the rightmost
  `margin-width` of the content box. The template reserves it on body blocks
  with `indent-right`; the engine does not change the page content box or make
  body measure automatic. `margin-width` must be positive and smaller than the
  content width (checked at style resolution). A footer template with a
  non-zero `margin-width` is an error, so the two placements cannot be
  confused.
- **Compilation.** Footnote definitions are still compiled once, in first
  reference order, with the existing number gutter
  (`footnote_number_column(font_size)`). For margin placement their measure is
  `margin-width - number_column` instead of the page measure. The blocks keep
  their footnote style and `BoxKind::Footnote`; no DocIR or Markdown syntax
  changes, and Markdown/LaTeX `\footnote` both feed margin notes.
- **Placement.** After pagination, each margin note is placed in the right
  column: `x = content_width - margin-width + column`, and the first block of a
  note is top-aligned with the reference line that carries the first mark.
  Notes on the same page stack in first-reference order; the gap is `0.75em`
  of the note style's font size. A note is never split across pages in this
  version; a note whose stack reaches past the content bottom is an overflow.
  When `placement: margin`, the page footnote area is empty
  (`footnoteHeight = 0`) and no footnote rule is drawn.
- **Pagination.** Margin notes do not consume the vertical text measure. They
  do constrain a page: the vertical K-P DP checks every candidate page for
  margin-column fit using the same natural-height and glue-stretch geometry
  that places the page (`assemble_page_blocks`). The anchors are the tops of
  the referring lines; stack geometry is evaluated with the page's stretch
  delta. A candidate whose notes would cross the content bottom is rejected
  unless it is a single-item page, in which case the item and its note own the
  page and `page.overflow` is set (same policy as an oversized box). The greedy
  fallback runs the same fit test, so the two strategies agree on the
  invariant. A margin note that is taller than the whole content box therefore
  survives only as a single-item overflow page instead of silently clipping.
- **Result geometry.** `Page.footnotes` carries the margin-note blocks with
  absolute content-origin `x`/`y` (the existing footer path keeps its
  page-bottom-relative blocks). `PagedLayout.footnote_placement` and
  `PagedLayout.footnote_margin_width` record the choice and the column width so
  renderers do not need the template. `footnote_numbers` and the `Numbering`
  pass are unchanged: numbers come from the marks on the referring lines, and
  only the first block of a note receives `Some(number)`.
- **Rendering.** SVG, HTML and PDF read `PagedLayout.footnote_placement`. For
  margin placement they skip the footnote rule and the bottom `footnote_top`
  offset, paint blocks at their absolute `x`/`y`, and draw the note number at
  the left edge of the margin column (`margin_left + content_width −
  footnote_margin_width`). The Studio overlay and inspect/selection indices
  keep the same block ordering; margin notes use no footnote-top offset.
- **Determinism/versioning.** `soma.template/9` and `soma.styles/7` keep their
  schema ids. The new template/style canonical fields are written only for
  `placement: margin`, so existing footer templates keep their hashes. No
  model, rules or vertical-cost version changes.

## Consequences

- Tufte-style templates can now put real notes in the wide right column. The
  prototype `examples/templates/tufte.yaml` uses `margin-width: 50mm`,
  `indent-right: 57mm` on body blocks (109 mm reading measure), and full-width
  tables, figures and code panels.
- Existing documents and templates are byte-identical: footer placement is the
  default and its canonical fields/code path are unchanged. All existing
  footnote tests (bottom area, rule, number column, page/section restarts)
  continue to pass untouched.
- A page can end earlier than its text fill alone would choose, because moving
  the referencing line to the next page may be the only way to fit its note.
  This is intentional and deterministic; the DP cost still uses the page text
  fill, with margin fit acting as feasibility.
- Notes longer than a page are allowed only on a single-item page and mark the
  page as overflow; the engine does not silently shrink or clip them.
- The Studio template list can expose the Tufte template as a built-in preset
  (it uses the existing serif metrics and bundled faces); no new font or
  metrics format is introduced.

## Alternatives considered

- **Add a margin-note block to DocIR and new Markdown syntax.** Rejected: it
  would duplicate the footnote pipeline, numbering and marks for the same
  user-visible object; GFM footnotes already carry the semantic relationship.
- **Place notes at the page bottom but right-aligned in the margin column.**
  Rejected: notes would not sit beside their reference line and would not be
  Tufte-style; the bottom footnote area already has a clear contract.
- **Let margin notes overflow below the content box.** Rejected: they would
  collide with the folio and surrounding pages; a single-item overflow page is
  explicit and reported.
- **Implement full margin floats (marginfigure/margintable) at the same
  time.** Rejected for this ADR: figures and tables already can take the full
  content width in a Tufte layout, and floats need a separate width/placement
  protocol. This ADR is limited to notes.
- **Mirror the wide margin on recto/verso pages.** Rejected for now: the page
  geometry is single-sided, and mirrored margins would require per-page margin
  resolution across layout and all renderers.
